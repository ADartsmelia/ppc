use std::io::Read;
use std::sync::{Arc, Mutex};
use std::time::Instant;
use anyhow::Result;
use crate::CodecOptions;
use crate::streaming::*;

/// Streaming session with live preview
pub struct StreamingSession {
    pub session_id: String,
    pub encoder: Arc<Mutex<MiddleOutStreamingEncoder>>,
    pub total_bytes: usize,
    pub chunks_processed: usize,
    pub priority_levels_sent: Vec<u8>,
    pub logs: Arc<Mutex<Vec<LogEntry>>>,
    pub start_time: Instant,
}

#[derive(Clone, Debug)]
pub struct LogEntry {
    pub timestamp: Instant,
    pub level: LogLevel,
    pub message: String,
    pub step: StreamingStep,
}

#[derive(Clone, Debug)]
pub enum LogLevel {
    Info,
    Debug,
    Progress,
    Warning,
    Error,
}

#[derive(Clone, Debug)]
pub enum StreamingStep {
    Initialization,
    Chunking,
    PivotDetection,
    Encoding,
    Streaming,
    Decoding,
    Complete,
}

impl StreamingSession {
    pub fn new(session_id: String, total_bytes: usize) -> Self {
        let logs = Arc::new(Mutex::new(Vec::new()));
        let encoder = Arc::new(Mutex::new(MiddleOutStreamingEncoder::new(&CodecOptions::default())));
        
        let mut session = Self {
            session_id,
            encoder,
            total_bytes,
            chunks_processed: 0,
            priority_levels_sent: Vec::new(),
            logs: logs.clone(),
            start_time: Instant::now(),
        };
        
        session.log(LogLevel::Info, StreamingStep::Initialization, 
                   &format!("Starting streaming session for {} bytes", total_bytes));
        
        session
    }
    
    pub fn log(&mut self, level: LogLevel, step: StreamingStep, message: &str) {
        let level_clone = level.clone();
        let step_clone = step.clone();
        
        let entry = LogEntry {
            timestamp: Instant::now(),
            level,
            message: message.to_string(),
            step,
        };
        
        let elapsed = entry.timestamp.duration_since(self.start_time);
        let formatted = format!("[{:.3}s] [{:?}] [{:?}] {}", 
                               elapsed.as_secs_f64(), level_clone, step_clone, message);
        
        println!("{}", formatted);
        
        if let Ok(mut logs) = self.logs.lock() {
            logs.push(entry);
            // Keep last 1000 log entries
            if logs.len() > 1000 {
                logs.remove(0);
            }
        }
    }
    
    pub fn feed_data<R: Read>(&mut self, reader: &mut R) -> Result<()> {
        self.log(LogLevel::Info, StreamingStep::Initialization, 
                "Reading input data...");
        
        {
            let mut enc = self.encoder.lock().map_err(|_| anyhow::anyhow!("Failed to lock encoder"))?;
            enc.feed_data(reader)?;
        }
        
        self.log(LogLevel::Progress, StreamingStep::Initialization,
                &format!("Read {} bytes total", self.total_bytes));
        
        Ok(())
    }
    
    pub fn process_chunks(&mut self) -> Result<()> {
        self.log(LogLevel::Info, StreamingStep::Chunking, 
                "Processing chunks with content-defined chunking...");
        
        let start_time = Instant::now();
        
        // Log before processing
        let total_bytes = self.total_bytes;
        self.log(LogLevel::Progress, StreamingStep::Chunking,
                &format!("Analyzing {} MB of data... This may take a moment...", total_bytes as f64 / 1024.0 / 1024.0));
        
        let (chunk_count, stats) = {
            let mut enc = self.encoder.lock().map_err(|_| anyhow::anyhow!("Failed to lock encoder"))?;
            enc.process_chunks()?;
            
            let chunk_count = enc.get_chunk_count();
            let stats = enc.get_pivot_statistics();
            
            (chunk_count, stats)
        };
        
        let elapsed = start_time.elapsed().as_secs_f64();
        self.chunks_processed = chunk_count;
        
        if elapsed > 0.1 {
            self.log(LogLevel::Progress, StreamingStep::Chunking,
                    &format!("✓ Found {} chunks in {:.2}s ({:.1} MB/s)", 
                            chunk_count, elapsed,
                            self.total_bytes as f64 / 1024.0 / 1024.0 / elapsed));
        } else {
            self.log(LogLevel::Progress, StreamingStep::Chunking,
                    &format!("✓ Found {} chunks", chunk_count));
        }
        
        // Analyze pivots
        self.log(LogLevel::Info, StreamingStep::PivotDetection,
                &format!("Detected {} pivot regions", stats.len()));
        
        for (chunk_id, pivot_pos, pivot_ratio) in stats.iter().take(5) {
            self.log(LogLevel::Debug, StreamingStep::PivotDetection,
                    &format!("Chunk {}: pivot at {} ({:.1}% into chunk)", 
                            chunk_id, pivot_pos, pivot_ratio));
        }
        
        Ok(())
    }
    
    pub fn stream_at_priority(&mut self, priority: Option<u8>, output: &mut Vec<u8>) -> Result<usize> {
        let priority_str = match priority {
            Some(p) => format!("Priority {}", p),
            None => "Full quality".to_string(),
        };
        
        self.log(LogLevel::Info, StreamingStep::Encoding,
                &format!("Encoding at {}...", priority_str));
        
        let (bytes_written, elapsed, ratio, speed) = {
            let mut enc = self.encoder.lock().map_err(|_| anyhow::anyhow!("Failed to lock encoder"))?;
            let start = Instant::now();
            let bytes_written = enc.stream_middle_out(output, priority)?;
            let elapsed = start.elapsed();
            
            let ratio = bytes_written as f64 / self.total_bytes as f64 * 100.0;
            let speed = (self.total_bytes as f64 / 1024.0 / 1024.0) / elapsed.as_secs_f64();
            
            (bytes_written, elapsed, ratio, speed)
        };
        
        self.log(LogLevel::Progress, StreamingStep::Encoding,
                &format!("Encoded {} bytes ({:.2}%) in {:.3}s ({:.1} MB/s)", 
                        bytes_written, ratio, elapsed.as_secs_f64(), speed));
        
        // Track all priority levels, including full quality (represented as 255)
        if let Some(p) = priority {
            self.priority_levels_sent.push(p);
        } else {
            // Full quality - use 255 as sentinel value
            self.priority_levels_sent.push(255);
        }
        
        Ok(bytes_written)
    }
    
    pub fn get_logs(&self, last_n: Option<usize>) -> Vec<LogEntry> {
        if let Ok(logs) = self.logs.lock() {
            if let Some(n) = last_n {
                logs.iter().rev().take(n).cloned().collect()
            } else {
                logs.clone()
            }
        } else {
            Vec::new()
        }
    }
    
    pub fn get_progress(&self) -> StreamingProgress {
        let elapsed = self.start_time.elapsed();
        let elapsed_sec = elapsed.as_secs_f64();
        
        // Determine current step and progress
        // Check if full quality (255) was sent
        let has_full_quality = self.priority_levels_sent.contains(&255);
        let current_step = if has_full_quality && self.priority_levels_sent.len() >= 4 {
            "Complete".to_string()
        } else if self.priority_levels_sent.len() == 3 && !has_full_quality {
            "Encoding (Full)".to_string()
        } else if self.priority_levels_sent.len() > 0 {
            let last_priority = self.priority_levels_sent.last().unwrap();
            if *last_priority == 255 {
                "Encoding (Full)".to_string()
            } else {
                format!("Encoding (P{})", last_priority)
            }
        } else if self.chunks_processed > 0 {
            "Pivot Detection".to_string()
        } else {
            "Chunking".to_string()
        };
        
        // Estimate progress: chunking -> encoding phases
        let progress_percent = if self.chunks_processed == 0 {
            // Still chunking - estimate based on time (rough)
            (elapsed_sec / 10.0).min(90.0) // Assume max 10s for chunking
        } else {
            // Chunking done, now encoding
            let encoding_phase = self.priority_levels_sent.len() as f64;
            let encoding_progress = encoding_phase / 4.0; // 4 phases: P0, P1, P2, Full
            90.0 + (encoding_progress * 10.0)
        };
        
        // Calculate ETA
        let estimated_remaining = if progress_percent > 0.1 && elapsed_sec > 0.1 {
            let remaining_percent = 100.0 - progress_percent;
            let rate = progress_percent / elapsed_sec;
            if rate > 0.0 {
                remaining_percent / rate
            } else {
                0.0
            }
        } else {
            -1.0 // Not enough data to estimate
        };
        
        StreamingProgress {
            session_id: self.session_id.clone(),
            elapsed_seconds: elapsed_sec,
            total_bytes: self.total_bytes,
            chunks_processed: self.chunks_processed,
            priority_levels_sent: self.priority_levels_sent.clone(),
            current_step,
            progress_percent: progress_percent.min(100.0),
            estimated_seconds_remaining: estimated_remaining.max(0.0),
            bytes_processed: (self.total_bytes as f64 * (progress_percent / 100.0)) as usize,
        }
    }
}

#[derive(Clone, Debug)]
pub struct StreamingProgress {
    pub session_id: String,
    pub elapsed_seconds: f64,
    pub total_bytes: usize,
    pub chunks_processed: usize,
    pub priority_levels_sent: Vec<u8>,
    pub current_step: String,
    pub progress_percent: f64,
    pub estimated_seconds_remaining: f64,
    pub bytes_processed: usize,
}

