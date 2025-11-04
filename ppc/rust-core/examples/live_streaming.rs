use std::io::Cursor;
use std::time::{Duration, Instant};
use ppc_core::{CodecOptions, streaming::MiddleOutStreamingEncoder, streaming::MiddleOutStreamingDecoder};

fn simulate_live_stream() {
    println!("=== Live Streaming Demo ===\n");
    
    // Simulate video frame data (in reality, this would come from a camera/encoder)
    let frame_data = b"FRAME_START".to_vec()
        .into_iter()
        .chain((0..1000).map(|i| (i % 256) as u8))
        .chain(b"FRAME_END".to_vec())
        .collect::<Vec<u8>>();
    
    // Repeat to simulate multiple frames
    let stream_data: Vec<u8> = frame_data.repeat(10);
    
    println!("Original stream: {} bytes\n", stream_data.len());
    
    // Create streaming encoder
    let mut encoder = MiddleOutStreamingEncoder::new(&CodecOptions::default());
    let mut data_reader: &[u8] = &stream_data;
    encoder.feed_data(&mut data_reader).unwrap();
    encoder.process_chunks().unwrap();
    
    // Get pivot statistics
    let stats = encoder.get_pivot_statistics();
    println!("Pivot Analysis:");
    for (chunk_id, pivot_pos, pivot_ratio) in stats.iter().take(5) {
        println!("  Chunk {}: pivot at position {} ({:.1}% into chunk)", 
                 chunk_id, pivot_pos, pivot_ratio);
    }
    println!();
    
    // Simulate streaming with different priority levels
    println!("Streaming Simulation:");
    
    let priority_levels = vec![
        (Some(0), "Priority 0 (Pivot only)"),
        (Some(1), "Priority 0-1 (Pivot + adjacent)"),
        (Some(2), "Priority 0-2 (Pivot + close)"),
        (None, "All priorities (Full quality)"),
    ];
    
    for (max_priority, description) in priority_levels {
        let mut stream_output = Vec::new();
        let start = Instant::now();
        encoder.stream_middle_out(&mut stream_output, max_priority).unwrap();
        let elapsed = start.elapsed();
        
        let ratio = stream_output.len() as f64 / stream_data.len() as f64 * 100.0;
        println!("  {}: {} bytes ({:.1}%) in {:?}", 
                 description, stream_output.len(), ratio, elapsed);
    }
    
    println!("\n=== Progressive Playback Demo ===\n");
    
    // Simulate progressive reception
    let mut decoder = MiddleOutStreamingDecoder::new();
    
    // Simulate network delays
    let priorities = vec![0u8, 1u8, 2u8, 3u8, 4u8];
    
    // Recreate encoder for each priority
    for priority in priorities {
        let mut encoder = MiddleOutStreamingEncoder::new(&CodecOptions::default());
        let mut reader = Cursor::new(&stream_data);
        encoder.feed_data(&mut reader).unwrap();
        encoder.process_chunks().unwrap();
        
        let mut stream_data_copy = Vec::new();
        encoder.stream_middle_out(&mut stream_data_copy, Some(priority)).unwrap();
        
        let mut reader: &[u8] = &stream_data_copy;
        let bytes_received = decoder.feed_streaming_data(&mut reader).unwrap();
        
        println!("Received priority {} data: {} bytes, {} chunks", 
                 priority, bytes_received, decoder.get_received_chunk_count());
        
        // Simulate network delay
        std::thread::sleep(Duration::from_millis(100));
    }
    
    println!("\n✓ Progressive streaming simulation complete!");
}

fn main() {
    simulate_live_stream();
}

