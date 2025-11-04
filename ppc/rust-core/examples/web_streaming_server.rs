use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Instant;
use anyhow::{Result, Context};
use tiny_http::{Server, Response, Method, Header};
use ppc_core::{CodecOptions, streaming::*};
use ppc_core::web_streaming::*;

// Simple HTTP server for web preview
struct WebServer {
    sessions: Arc<Mutex<HashMap<String, Arc<Mutex<StreamingSession>>>>>,
    port: u16,
}

impl WebServer {
    fn new(port: u16) -> Self {
        Self {
            sessions: Arc::new(Mutex::new(HashMap::new())),
            port,
        }
    }
    
    fn create_session(&self, file_path: &str) -> Result<String> {
        // Use system time for unique session ID
        let session_id = format!("session_{}", std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos());
        
        // Read file metadata first
        let metadata = std::fs::metadata(file_path)
            .with_context(|| format!("Failed to open file: {}", file_path))?;
        let file_size = metadata.len() as usize;
        
        // Create empty session first (will be populated in background)
        let session = StreamingSession::new(session_id.clone(), file_size);
        
        // Store session immediately
        let sessions = Arc::clone(&self.sessions);
        if let Ok(mut s) = sessions.lock() {
            s.insert(session_id.clone(), Arc::new(Mutex::new(session)));
        }
        
        Ok(session_id)
    }
    
    fn process_session_in_background(&self, session_id: String, file_path: String) {
        let sessions = Arc::clone(&self.sessions);
        eprintln!("[DEBUG] Starting background processing for session {}", session_id);
        thread::spawn(move || {
            // Wait a moment for web server to start
            thread::sleep(std::time::Duration::from_millis(500));
            eprintln!("[DEBUG] Background thread started, processing file: {}", file_path);
            
            // Get session - clone Arc before releasing lock
            let session_arc = {
                let guard = sessions.lock().unwrap();
                Arc::clone(guard.get(&session_id).expect("Session should exist"))
            }; // guard is dropped here
            
            // Process in background - locks are brief to allow API access
            if let Ok(mut session) = session_arc.lock() {
                eprintln!("[DEBUG] Session locked, reading file...");
                if let Ok(mut file) = File::open(&file_path) {
                    if let Err(e) = session.feed_data(&mut file) {
                        session.log(LogLevel::Error, StreamingStep::Initialization,
                                   &format!("Error reading file: {}", e));
                        return;
                    }
                }
                
                session.log(LogLevel::Info, StreamingStep::Chunking,
                          "Starting chunk processing...");
            }
            
            let chunk_start = Instant::now();
            if let Ok(mut session) = session_arc.lock() {
                if let Err(e) = session.process_chunks() {
                    session.log(LogLevel::Error, StreamingStep::Chunking,
                              &format!("Error processing chunks: {}", e));
                    return;
                }
            }
            
            let chunk_elapsed = chunk_start.elapsed().as_secs_f64();
            if let Ok(mut session) = session_arc.lock() {
                session.log(LogLevel::Progress, StreamingStep::Chunking,
                          &format!("Chunking completed in {:.2}s", chunk_elapsed));
            }
            
            // Encode at different priorities
            let priorities = vec![Some(0), Some(1), Some(2), None];
            let priority_names = vec!["P0 (Pivot)", "P1 (Adjacent)", "P2 (Close)", "Full"];
            
            if let Ok(mut session) = session_arc.lock() {
                session.log(LogLevel::Info, StreamingStep::Encoding,
                          "Starting encoding at different priority levels...");
            }
            
            for (priority, name) in priorities.iter().zip(priority_names.iter()) {
                let encode_start = Instant::now();
                let mut output = Vec::new();
                
                let bytes_result = {
                    if let Ok(mut session) = session_arc.lock() {
                        session.stream_at_priority(*priority, &mut output)
                    } else {
                        Err(anyhow::anyhow!("Failed to lock session"))
                    }
                };
                
                if let Ok(bytes) = bytes_result {
                    let encode_elapsed = encode_start.elapsed().as_secs_f64();
                    let mb = bytes as f64 / 1024.0 / 1024.0;
                    if let Ok(mut session) = session_arc.lock() {
                        session.log(LogLevel::Progress, StreamingStep::Streaming,
                                   &format!("✓ {} ready: {} bytes ({:.2} MB) in {:.3}s", 
                                           name, bytes, mb, encode_elapsed));
                    }
                } else {
                    if let Ok(mut session) = session_arc.lock() {
                        session.log(LogLevel::Warning, StreamingStep::Streaming,
                                   &format!("✗ Failed to encode {}", name));
                    }
                }
                thread::sleep(std::time::Duration::from_millis(100));
            }
            
            {
                let mut session = session_arc.lock().unwrap();
                session.log(LogLevel::Info, StreamingStep::Complete,
                          "All encoding phases completed!");
            }
        });
    }
    
    fn stream_session(&self, session_id: &str, priority: Option<u8>) -> Result<Vec<u8>> {
        let sessions = Arc::clone(&self.sessions);
        if let Ok(sessions_map) = sessions.lock() {
            if let Some(session_arc) = sessions_map.get(session_id) {
                if let Ok(mut session) = session_arc.lock() {
                    let mut output = Vec::new();
                    session.stream_at_priority(priority, &mut output)?;
                    session.log(LogLevel::Info, StreamingStep::Streaming,
                               "Stream data ready");
                    return Ok(output);
                }
            }
        }
        Err(anyhow::anyhow!("Session not found"))
    }
    
    fn get_session_logs(&self, session_id: &str) -> Vec<LogEntry> {
        let sessions = Arc::clone(&self.sessions);
        if let Ok(sessions_map) = sessions.lock() {
            eprintln!("[DEBUG] Looking for session {} in {} sessions", session_id, sessions_map.len());
            if let Some(session_arc) = sessions_map.get(session_id) {
                if let Ok(session) = session_arc.lock() {
                    let logs = session.get_logs(None);
                    eprintln!("[DEBUG] Found session, returning {} logs", logs.len());
                    return logs;
                }
            } else {
                eprintln!("[DEBUG] Session {} not found in map", session_id);
                for (id, _) in sessions_map.iter() {
                    eprintln!("[DEBUG] Available session: {}", id);
                }
            }
        }
        Vec::new()
    }
    
    fn get_session_progress(&self, session_id: &str) -> Option<StreamingProgress> {
        let sessions = Arc::clone(&self.sessions);
        if let Ok(sessions_map) = sessions.lock() {
            if let Some(session_arc) = sessions_map.get(session_id) {
                if let Ok(session) = session_arc.lock() {
                    return Some(session.get_progress());
                }
            }
        }
        None
    }
    
    fn serve(&self, session_id: String) -> Result<()> {
        let addr = format!("127.0.0.1:{}", self.port);
        let server = Server::http(&addr)
            .map_err(|e| anyhow::anyhow!("Failed to start HTTP server on {}: {}", addr, e))?;
        
        println!("🌐 Web server started at http://{}", addr);
        println!("📊 Opening browser...");
        
        // Open browser
        let url = format!("http://localhost:{}", self.port);
        if let Err(e) = webbrowser::open(&url) {
            eprintln!("⚠️  Failed to open browser: {}. Please open {} manually", e, url);
        }
        
        println!("\n✅ Browser opened! Processing video in background...\n");
        
        // Encoding happens in process_session_in_background after chunks are ready
        
        // Handle requests
        for request in server.incoming_requests() {
            let method = request.method();
            let url = request.url();
            
            match (method, url) {
                (Method::Get, "/") => {
                    // Serve HTML
                    let html = include_str!("../web/preview.html");
                    let response = Response::from_string(html)
                        .with_header(Header::from_bytes(&b"Content-Type"[..], &b"text/html"[..]).unwrap());
                    if let Err(e) = request.respond(response) {
                        eprintln!("Error responding: {}", e);
                    }
                }
                (Method::Get, "/api/logs") => {
                    // Get logs as JSON
                    let logs = self.get_session_logs(&session_id);
                    eprintln!("[DEBUG] API /api/logs called for session {}: {} logs", session_id, logs.len());
                    let start_time = if let Some(first_log) = logs.first() {
                        first_log.timestamp
                    } else {
                        Instant::now()
                    };
                    let json_logs: Vec<_> = logs.iter().map(|log| {
                        let elapsed = log.timestamp.duration_since(start_time).as_secs_f64();
                        let level_str = match log.level {
                            LogLevel::Info => "info",
                            LogLevel::Debug => "debug",
                            LogLevel::Progress => "progress",
                            LogLevel::Warning => "warning",
                            LogLevel::Error => "error",
                        };
                        let step_str = match log.step {
                            StreamingStep::Initialization => "Initialization",
                            StreamingStep::Chunking => "Chunking",
                            StreamingStep::PivotDetection => "PivotDetection",
                            StreamingStep::Encoding => "Encoding",
                            StreamingStep::Streaming => "Streaming",
                            StreamingStep::Decoding => "Decoding",
                            StreamingStep::Complete => "Complete",
                        };
                        // Escape JSON special characters properly
                        let msg = log.message
                            .replace('\\', "\\\\")
                            .replace('"', "\\\"")
                            .replace('\n', "\\n")
                            .replace('\r', "\\r")
                            .replace('\t', "\\t");
                        format!(r#"{{"time":{:.3},"level":"{}","step":"{}","message":"{}"}}"#,
                                elapsed, level_str, step_str, msg)
                    }).collect();
                    let json = format!("[{}]", json_logs.join(","));
                    let response = Response::from_string(json)
                        .with_header(Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]).unwrap())
                        .with_header(Header::from_bytes(&b"Access-Control-Allow-Origin"[..], &b"*"[..]).unwrap());
                    if let Err(e) = request.respond(response) {
                        eprintln!("Error responding: {}", e);
                    }
                }
                (Method::Get, "/api/progress") => {
                    // Get progress as JSON
                    let progress = self.get_session_progress(&session_id);
                    eprintln!("[DEBUG] API /api/progress called for session {}: {:?}", session_id, progress.is_some());
                    let json = if let Some(p) = progress {
                        let eta_str = if p.estimated_seconds_remaining >= 0.0 {
                            format!("{:.1}", p.estimated_seconds_remaining)
                        } else {
                            "-".to_string()
                        };
                        format!(r#"{{"session_id":"{}","elapsed":{:.3},"total_bytes":{},"chunks":{},"priorities":{:?},"current_step":"{}","progress_percent":{:.1},"eta_seconds":{},"bytes_processed":{}}}"#,
                                p.session_id, p.elapsed_seconds, p.total_bytes, p.chunks_processed, 
                                p.priority_levels_sent, p.current_step, p.progress_percent, eta_str, p.bytes_processed)
                    } else {
                        r#"{"error":"session not found"}"#.to_string()
                    };
                    let response = Response::from_string(json)
                        .with_header(Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]).unwrap())
                        .with_header(Header::from_bytes(&b"Access-Control-Allow-Origin"[..], &b"*"[..]).unwrap());
                    if let Err(e) = request.respond(response) {
                        eprintln!("Error responding: {}", e);
                    }
                }
                (Method::Get, url) if url.starts_with("/api/stream/") => {
                    // Extract session_id and priority from URL
                    let parts: Vec<&str> = url.trim_start_matches("/api/stream/").split('?').collect();
                    let req_session_id = parts[0];
                    let priority = request.url().split('?').nth(1)
                        .and_then(|q| q.split('&').find(|p| p.starts_with("priority=")))
                        .and_then(|p| p.split('=').nth(1))
                        .and_then(|p| {
                            if p == "full" || p == "null" {
                                None
                            } else {
                                p.parse::<u8>().ok()
                            }
                        });
                    
                    if req_session_id == session_id {
                        match self.stream_session(req_session_id, priority) {
                            Ok(data) => {
                                let response = Response::from_data(data)
                                    .with_header(Header::from_bytes(&b"Content-Type"[..], &b"application/octet-stream"[..]).unwrap())
                                    .with_header(Header::from_bytes(&b"Access-Control-Allow-Origin"[..], &b"*"[..]).unwrap());
                                if let Err(e) = request.respond(response) {
                                    eprintln!("Error responding with stream: {}", e);
                                }
                            }
                            Err(e) => {
                                eprintln!("Error streaming session {}: {}", req_session_id, e);
                                let response = Response::from_string(format!(r#"{{"error":"{}"}}"#, e))
                                    .with_status_code(500)
                                    .with_header(Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]).unwrap());
                                let _ = request.respond(response);
                            }
                        }
                    } else {
                        let response = Response::from_string(r#"{"error":"session not found"}"#)
                            .with_status_code(404)
                            .with_header(Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]).unwrap());
                        let _ = request.respond(response);
                    }
                }
                _ => {
                    let response = Response::from_string("Not Found").with_status_code(404);
                    let _ = request.respond(response);
                }
            }
        }
        
        Ok(())
    }
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    
    if args.len() < 2 {
        eprintln!("Usage: {} <video_file>", args[0]);
        eprintln!("\nStarts web server for live streaming preview.");
        eprintln!("Automatically opens browser at http://localhost:8080");
        std::process::exit(1);
    }
    
    let file_path = &args[1];
    let server = WebServer::new(8080);
    
    println!("=== Web Streaming Server ===");
    println!("Processing file: {}", file_path);
    println!();
    
    // Create empty session first (fast)
    let session_id = server.create_session(file_path)?;
    println!("Session created: {}", session_id);
    println!();
    
    // Start processing in background
    let file_path_clone = file_path.to_string();
    server.process_session_in_background(session_id.clone(), file_path_clone);
    
    // Start web server immediately (blocks)
    println!("🚀 Starting web server...\n");
    server.serve(session_id)?;
    
    Ok(())
}
