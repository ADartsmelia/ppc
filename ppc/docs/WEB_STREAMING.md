# Web Streaming with Live Preview and Logs

## Overview

The web streaming server provides a live preview interface with detailed logging of the streaming process. It demonstrates middle-out compression with step-by-step visibility into each phase.

## Features

### 1. **Detailed Process Logging**
- Real-time log entries with timestamps
- Categorized by log level (Info, Debug, Progress, Warning, Error)
- Tracked by processing step (Initialization, Chunking, PivotDetection, Encoding, Streaming, Decoding, Complete)

### 2. **Live Preview**
- HTML interface for visual monitoring
- Real-time progress bars
- Compression statistics
- Priority-based streaming controls

### 3. **Step-by-Step Process Visibility**
The server logs every major step:

```
[0.000s] [Info] [Initialization] Starting streaming session for 20911438 bytes
[0.000s] [Info] [Initialization] Reading input data...
[0.003s] [Progress] [Initialization] Read 20911438 bytes total
[0.003s] [Info] [Chunking] Processing chunks with content-defined chunking...
[0.025s] [Progress] [Chunking] Found 23 chunks
[0.025s] [Info] [PivotDetection] Detected 15 pivot regions
[0.025s] [Debug] [PivotDetection] Chunk 0: pivot at 142 (23.5% into chunk)
[0.026s] [Info] [Encoding] Encoding at Priority 0...
[0.028s] [Progress] [Encoding] Encoded 87523 bytes (0.42%) in 0.002s (985.2 MB/s)
```

## Usage

### Command Line (Console Logs)

```bash
cd ppc/rust-core
cargo build --release --example web_streaming_server
./target/release/examples/web_streaming_server <video_file>
```

### What You'll See

1. **Session Initialization**
   - File size reading
   - Data loading progress

2. **Chunking Phase**
   - Content-defined chunking with Rabin-Karp
   - Chunk count and boundaries

3. **Pivot Detection**
   - High-entropy region identification
   - Pivot positions within chunks

4. **Encoding Phase**
   - Priority-based encoding (P0, P1, P2, Full)
   - Compression ratios
   - Encoding speeds

5. **Session Summary**
   - Total processing time
   - Chunks processed
   - Priority levels sent

## Log Levels

- **Info**: General process information
- **Debug**: Detailed technical information (pivot positions, chunk details)
- **Progress**: Completion milestones (bytes read, chunks found, encoding complete)
- **Warning**: Non-critical issues
- **Error**: Critical failures

## Processing Steps

1. **Initialization**: Setting up session, reading input
2. **Chunking**: Content-defined chunking with Rabin-Karp algorithm
3. **PivotDetection**: Finding high-entropy pivot points
4. **Encoding**: Middle-out compression at various priority levels
5. **Streaming**: Ready-to-send data
6. **Decoding**: (Future) Client-side decoding
7. **Complete**: Session finished

## Architecture

### Core Components

- **StreamingSession**: Manages encoding session with logging
- **WebServer**: Handles session management and streaming
- **LogEntry**: Structured log entries with metadata

### Example Output

```
=== Web Streaming Server ===
Processing file: test.mp4

[0.000s] [Info] [Initialization] Starting streaming session for 20911438 bytes
[0.000s] [Info] [Initialization] Reading input data...
[0.003s] [Progress] [Initialization] Read 20911438 bytes total

=== Streaming Process (with logs) ===

--- Streaming at P0 (Pivot) ---
[0.025s] [Info] [Encoding] Encoding at Priority 0...
[0.028s] [Progress] [Encoding] Encoded 87523 bytes (0.42%) in 0.002s (985.2 MB/s)
  ✓ 87523 bytes encoded

--- Streaming at P1 (Adjacent) ---
[0.028s] [Info] [Encoding] Encoding at Priority 1...
[0.031s] [Progress] [Encoding] Encoded 209114 bytes (1.00%) in 0.003s (987.5 MB/s)
  ✓ 209114 bytes encoded

=== Session Summary ===
Session ID: session_123456789
Total bytes: 20911438 (19.94 MB)
Chunks processed: 23
Priority levels sent: [0, 1, 2]
Elapsed time: 0.125s
```

## Web Interface (Future)

The HTML preview interface (`web/preview.html`) is ready for integration with a full HTTP server. It includes:

- Video preview area
- Priority control buttons (P0, P1, P2, Full)
- Live log viewer
- Progress bars
- Compression statistics

## Next Steps

1. Add HTTP server (e.g., using `actix-web` or `warp`)
2. WebSocket support for real-time log streaming
3. Video player integration for actual playback
4. Metrics dashboard for performance monitoring

## Benefits

- **Visibility**: See exactly what happens at each step
- **Debugging**: Identify bottlenecks in the streaming process
- **Education**: Understand middle-out compression flow
- **Monitoring**: Track performance metrics in real-time

