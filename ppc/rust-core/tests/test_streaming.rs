use ppc_core::{CodecOptions, streaming::MiddleOutStreamingEncoder, streaming::MiddleOutStreamingDecoder};

#[test]
fn test_streaming_encoder() {
    // Simulate video frame data
    let frame_data: Vec<u8> = (0..5000)
        .map(|i| {
            // Create pattern: repetitive with some variation
            if i % 100 < 90 {
                (i / 10) as u8
            } else {
                (i * 17) as u8 // Higher entropy region
            }
        })
        .collect();
    
    let mut encoder = MiddleOutStreamingEncoder::new(&CodecOptions::default());
    let mut reader: &[u8] = &frame_data;
    encoder.feed_data(&mut reader).unwrap();
    encoder.process_chunks().unwrap();
    
    // Check pivot statistics
    let stats = encoder.get_pivot_statistics();
    assert!(!stats.is_empty());
    
    println!("Streaming encoder test: {} chunks with pivots", stats.len());
}

#[test]
fn test_progressive_streaming() {
    let data: Vec<u8> = (0..10000).map(|i| (i % 256) as u8).collect();
    
    let mut encoder = MiddleOutStreamingEncoder::new(&CodecOptions::default());
    let mut reader: &[u8] = &data;
    encoder.feed_data(&mut reader).unwrap();
    encoder.process_chunks().unwrap();
    
    // Test streaming at different priority levels
    let mut output_p0 = Vec::new();
    encoder.stream_middle_out(&mut output_p0, Some(0)).unwrap();
    
    let mut encoder = MiddleOutStreamingEncoder::new(&CodecOptions::default());
    let mut reader: &[u8] = &data;
    encoder.feed_data(&mut reader).unwrap();
    encoder.process_chunks().unwrap();
    let mut output_p1 = Vec::new();
    encoder.stream_middle_out(&mut output_p1, Some(1)).unwrap();
    
    let mut encoder = MiddleOutStreamingEncoder::new(&CodecOptions::default());
    let mut reader: &[u8] = &data;
    encoder.feed_data(&mut reader).unwrap();
    encoder.process_chunks().unwrap();
    let mut output_all = Vec::new();
    encoder.stream_middle_out(&mut output_all, None).unwrap();
    
    // Higher priority should be smaller
    assert!(output_p0.len() <= output_p1.len());
    assert!(output_p1.len() <= output_all.len());
    
    println!("Progressive streaming: P0={} bytes, P1={} bytes, All={} bytes",
             output_p0.len(), output_p1.len(), output_all.len());
}

#[test]
fn test_streaming_decoder() {
    let data = b"test streaming data".repeat(100);
    
    let mut encoder = MiddleOutStreamingEncoder::new(&CodecOptions::default());
    let mut reader: &[u8] = &data;
    encoder.feed_data(&mut reader).unwrap();
    encoder.process_chunks().unwrap();
    
    // Encode at priority 0
    let mut encoded = Vec::new();
    encoder.stream_middle_out(&mut encoded, Some(0)).unwrap();
    
    // Decode progressively
    let mut decoder = MiddleOutStreamingDecoder::new();
    let mut reader: &[u8] = &encoded;
    let bytes_read = decoder.feed_streaming_data(&mut reader).unwrap();
    
    assert_eq!(bytes_read, encoded.len());
    assert!(decoder.get_received_chunk_count() > 0);
    
    println!("Streaming decoder: received {} bytes, {} chunks",
             bytes_read, decoder.get_received_chunk_count());
}

