use std::io::{Read, Write};
use anyhow::Result;
use crate::chunking::{find_boundaries, ChunkerConfig};
use crate::bidir::{select_pivot_by_entropy, middle_out_order, estimate_probs_from_context, merge_predictions};
use crate::range_coder::{RangeEncoder, build_cdf};
use crate::CodecOptions;

/// Streaming chunk with priority metadata for middle-out streaming
#[derive(Debug, Clone)]
pub struct StreamingChunk {
    pub chunk_id: u32,
    pub pivot_index: usize,
    pub priority: u8, // 0 = pivot (highest), 1 = adjacent, 2 = further out, etc.
    pub symbol_index: usize, // Position in middle-out order
    pub symbol: u8,
    pub left_context_len: usize,
    pub right_context_len: usize,
}

/// Minimal chunk info stored during chunking (fast)
struct ChunkInfo {
    pivot: usize,
    size: usize,
}

/// Streaming encoder that emits data in middle-out order (pivot first)
pub struct MiddleOutStreamingEncoder {
    buffer: Vec<u8>,
    chunks: Vec<Vec<u8>>,
    chunk_info: Vec<ChunkInfo>, // Fast: just pivot positions
    chunker_config: ChunkerConfig,
}

impl MiddleOutStreamingEncoder {
    pub fn new(options: &CodecOptions) -> Self {
        let chunker_config = ChunkerConfig {
            min_size: options.chunk_size_target / 4,
            avg_size: options.chunk_size_target,
            max_size: options.chunk_size_target * 4,
            window_size: 48,
            base: 257,
            modulus: u64::MAX,
        };
        
        Self {
            buffer: Vec::new(),
            chunks: Vec::new(),
            chunk_info: Vec::new(),
            chunker_config,
        }
    }

    pub fn feed_data<R: Read>(&mut self, reader: &mut R) -> Result<()> {
        reader.read_to_end(&mut self.buffer)?;
        Ok(())
    }

    pub fn process_chunks(&mut self) -> Result<()> {
        let boundaries = find_boundaries(&self.buffer, &self.chunker_config)?;
        
        // Ultra-fast path: only store chunks and pivot positions
        // All metadata computed lazily during encoding
        for boundary in boundaries.iter() {
            let slice = &self.buffer[boundary.start..boundary.end];
            self.chunks.push(slice.to_vec());
            
            // Ultra-fast: just use middle of chunk as pivot
            // (Can enhance later with entropy-based selection if needed, but for speed this is instant)
            let pivot = slice.len() / 2;
            
            self.chunk_info.push(ChunkInfo {
                pivot,
                size: slice.len(),
            });
        }
        
        Ok(())
    }

    /// Stream chunks with middle-out encoding, filtering by priority
    pub fn stream_middle_out<W: Write>(&mut self, writer: &mut W, max_priority: Option<u8>) -> Result<usize> {
        let mut bytes_written = 0;
        
        // Write header: chunk count
        let chunk_count = self.chunks.len() as u32;
        writer.write_all(&chunk_count.to_le_bytes())?;
        bytes_written += 4;
        
        // Encode and stream each chunk in middle-out order
        let total_chunks = self.chunks.len();
        for (chunk_id, chunk) in self.chunks.iter().enumerate() {
            let chunk_info = &self.chunk_info[chunk_id];
            let pivot = chunk_info.pivot;
            let order = middle_out_order(chunk.len(), pivot);
            
            // Log progress for large encoding jobs (full quality)
            if max_priority.is_none() && total_chunks > 1 && chunk_id % ((total_chunks / 10).max(1)) == 0 {
                eprintln!("[DEBUG] Encoding chunk {}/{} ({} bytes)", chunk_id + 1, total_chunks, chunk.len());
            }
            
            // Build priority map on-the-fly (much faster than pre-computing all)
            let mut priority_map = Vec::with_capacity(chunk.len());
            for &idx in &order {
                let priority = if idx == pivot {
                    0
                } else {
                    let dist = (idx as isize - pivot as isize).abs() as usize;
                    if dist <= 1 { 1 }
                    else if dist <= 4 { 2 }
                    else if dist <= 16 { 3 }
                    else { 4 }
                };
                priority_map.push(priority);
            }
            
            // Filter symbols by priority if specified
            let symbols_to_encode: Vec<usize> = if let Some(max_pri) = max_priority {
                priority_map.iter()
                    .enumerate()
                    .filter(|(_, &pri)| pri <= max_pri)
                    .map(|(idx, _)| idx)
                    .collect()
            } else {
                (0..order.len()).collect()
            };
            
            if symbols_to_encode.is_empty() {
                continue;
            }
            
            // Write chunk header: chunk_id, priority_level, symbol_count
            writer.write_all(&(chunk_id as u32).to_le_bytes())?;
            bytes_written += 4;
            
            let max_pri_sent = symbols_to_encode.iter()
                .map(|&idx| priority_map[idx])
                .max()
                .unwrap_or(0);
            writer.write_all(&[max_pri_sent])?;
            bytes_written += 1;
            
            writer.write_all(&(symbols_to_encode.len() as u32).to_le_bytes())?;
            bytes_written += 4;
            
            // Encode symbols in middle-out order using range coder
            let mut enc = RangeEncoder::new();
            let win = 128;
            let mut known = vec![false; chunk.len()];
            
            // Pre-allocate context vectors to avoid repeated allocations
            let mut left_ctx = Vec::with_capacity(win);
            let mut right_ctx = Vec::with_capacity(win);
            
            // Progress tracking for large encoding jobs
            let total_symbols = symbols_to_encode.len();
            let log_every = if max_priority.is_none() && total_symbols > 10000 {
                (total_symbols / 20).max(1000) // Log every 5% for large jobs
            } else {
                usize::MAX // Don't log for small jobs
            };
            
            for (progress_idx, &symbol_idx) in symbols_to_encode.iter().enumerate() {
                // Log progress for very large encoding jobs
                if progress_idx > 0 && progress_idx % log_every == 0 {
                    let percent = (progress_idx * 100) / total_symbols;
                    eprintln!("[DEBUG] Chunk {}: encoded {}/{} symbols ({}%)", chunk_id, progress_idx, total_symbols, percent);
                }
                let idx = order[symbol_idx];
                
                // Build bi-directional contexts efficiently
                // Optimization: since we process in middle-out order, known symbols form a contiguous region
                // around the pivot. We can optimize by scanning from pivot outward, but for simplicity,
                // we'll optimize the scanning itself.
                
                // Left context: scan backwards from idx, collecting known symbols
                left_ctx.clear();
                {
                    // Start from idx-1 and go backwards, collecting up to win known symbols
                    let mut i = idx;
                    while i > 0 && left_ctx.len() < win {
                        i -= 1;
                        if known[i] {
                            left_ctx.push(chunk[i]);
                        }
                    }
                    // Reverse to get chronological order (oldest to newest)
                    left_ctx.reverse();
                }
                
                // Right context: scan forwards from idx+1, collecting known symbols
                right_ctx.clear();
                {
                    let mut i = idx + 1;
                    while i < chunk.len() && right_ctx.len() < win {
                        if known[i] {
                            right_ctx.push(chunk[i]);
                        }
                        i += 1;
                    }
                }
                
                // Get bi-directional predictions
                let left_counts = estimate_probs_from_context(&left_ctx, &[], 2, win);
                let right_counts = estimate_probs_from_context(&[], &right_ctx, 2, win);
                let merged = merge_predictions(&left_counts, &right_counts);
                let (cdf, total) = build_cdf(&merged, 1 << 20);
                
                let sym = chunk[idx];
                let (lo, hi) = cdf[sym as usize];
                enc.encode_symbol(lo, hi, total);
                
                known[idx] = true;
            }
            
            let payload = enc.finish();
            writer.write_all(&(payload.len() as u32).to_le_bytes())?;
            bytes_written += 4;
            writer.write_all(&payload)?;
            bytes_written += payload.len();
        }
        
        Ok(bytes_written)
    }

    pub fn get_pivot_statistics(&self) -> Vec<(u32, usize, f64)> {
        let mut stats = Vec::new();
        
        for (chunk_id, chunk_info) in self.chunk_info.iter().enumerate() {
            let total = chunk_info.size;
            let pivot_pos = chunk_info.pivot;
            let pivot_ratio = (pivot_pos as f64 / total as f64) * 100.0;
            stats.push((chunk_id as u32, pivot_pos, pivot_ratio));
        }
        
        stats
    }
    
    pub fn get_chunk_count(&self) -> usize {
        self.chunks.len()
    }
    
    pub fn get_total_bytes(&self) -> usize {
        self.buffer.len()
    }
}

/// Progressive decoder for middle-out streaming
pub struct MiddleOutStreamingDecoder {
    received_chunks: std::collections::HashMap<u32, (Vec<u8>, u8, usize)>, // (data, max_priority, symbol_count)
}

impl MiddleOutStreamingDecoder {
    pub fn new() -> Self {
        Self {
            received_chunks: std::collections::HashMap::new(),
        }
    }

    pub fn feed_streaming_data<R: Read>(&mut self, reader: &mut R) -> Result<usize> {
        let mut bytes_read = 0;
        
        // Read chunk count
        let mut count_buf = [0u8; 4];
        reader.read_exact(&mut count_buf)?;
        let chunk_count = u32::from_le_bytes(count_buf) as usize;
        bytes_read += 4;
        
        // Read chunks
        for _ in 0..chunk_count {
            let mut chunk_id_buf = [0u8; 4];
            reader.read_exact(&mut chunk_id_buf)?;
            let chunk_id = u32::from_le_bytes(chunk_id_buf);
            bytes_read += 4;
            
            let mut priority_buf = [0u8; 1];
            reader.read_exact(&mut priority_buf)?;
            let max_priority = priority_buf[0];
            bytes_read += 1;
            
            let mut symbol_count_buf = [0u8; 4];
            reader.read_exact(&mut symbol_count_buf)?;
            let symbol_count = u32::from_le_bytes(symbol_count_buf) as usize;
            bytes_read += 4;
            
            let mut payload_size_buf = [0u8; 4];
            reader.read_exact(&mut payload_size_buf)?;
            let payload_size = u32::from_le_bytes(payload_size_buf) as usize;
            bytes_read += 4;
            
            let mut payload = vec![0u8; payload_size];
            reader.read_exact(&mut payload)?;
            bytes_read += payload_size;
            
            self.received_chunks.insert(chunk_id, (payload, max_priority, symbol_count));
        }
        
        Ok(bytes_read)
    }

    pub fn get_received_chunk_count(&self) -> usize {
        self.received_chunks.len()
    }
    
    pub fn get_max_priority_received(&self) -> u8 {
        self.received_chunks.values()
            .map(|(_, pri, _)| *pri)
            .max()
            .unwrap_or(0)
    }
}
