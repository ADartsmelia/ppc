use ppc_core::{CodecOptions, streaming::*};
use std::io::Cursor;

#[test]
fn test_middle_out_streaming_encoder() {
    // Test data that benefits from middle-out
    let data: Vec<u8> = (0..50000)
        .map(|i| {
            // Create pattern with varying entropy
            if i % 1000 < 900 {
                (i / 100) as u8 // Low entropy region
            } else {
                (i * 7919) as u8 // High entropy region (pivot)
            }
        })
        .collect();
    
    let mut encoder = MiddleOutStreamingEncoder::new(&CodecOptions::default());
    let mut reader = Cursor::new(&data);
    encoder.feed_data(&mut reader).unwrap();
    encoder.process_chunks().unwrap();
    
    // Test streaming at different priority levels
    let mut p0_output = Vec::new();
    encoder.stream_middle_out(&mut p0_output, Some(0)).unwrap();
    
    let mut encoder = MiddleOutStreamingEncoder::new(&CodecOptions::default());
    let mut reader = Cursor::new(&data);
    encoder.feed_data(&mut reader).unwrap();
    encoder.process_chunks().unwrap();
    
    let mut full_output = Vec::new();
    encoder.stream_middle_out(&mut full_output, None).unwrap();
    
    // P0 should be much smaller than full
    assert!(p0_output.len() < full_output.len(), 
            "Priority 0 should be smaller than full. P0: {}, Full: {}", 
            p0_output.len(), full_output.len());
    
    println!("✓ Middle-out streaming: P0={} bytes, Full={} bytes ({:.1}% reduction)",
             p0_output.len(), full_output.len(),
             (1.0 - p0_output.len() as f64 / full_output.len() as f64) * 100.0);
}

#[test]
fn test_progressive_streaming() {
    let data = b"The quick brown fox jumps over the lazy dog.".repeat(100);
    
    let mut encoder = MiddleOutStreamingEncoder::new(&CodecOptions::default());
    let mut reader = Cursor::new(&data);
    encoder.feed_data(&mut reader).unwrap();
    encoder.process_chunks().unwrap();
    
    // Test progressive priority levels
    let priorities = vec![Some(0), Some(1), Some(2), None];
    let mut sizes = Vec::new();
    
    for priority in priorities {
        let mut encoder = MiddleOutStreamingEncoder::new(&CodecOptions::default());
        let mut reader = Cursor::new(&data);
        encoder.feed_data(&mut reader).unwrap();
        encoder.process_chunks().unwrap();
        
        let mut output = Vec::new();
        encoder.stream_middle_out(&mut output, priority).unwrap();
        sizes.push(output.len());
    }
    
    // Sizes should increase as priority increases
    for i in 1..sizes.len() {
        assert!(sizes[i] >= sizes[i-1], 
                "Size should increase with priority. P{}: {}, P{}: {}",
                i-1, sizes[i-1], i, sizes[i]);
    }
    
    println!("✓ Progressive streaming sizes: {:?}", sizes);
}

#[test]
fn test_middle_out_vs_static() {
    // Test with data that should benefit from middle-out
    let data: Vec<u8> = {
        let mut v = Vec::new();
        // Create pattern: repetitive sections with unique transitions
        for i in 0..10000 {
            if i % 100 < 95 {
                v.push(65u8); // Repeated 'A'
            } else {
                v.push((i * 13) as u8); // Unique transition (pivot region)
            }
        }
        v
    };
    
    // Encode with middle-out streaming
    let mut encoder = MiddleOutStreamingEncoder::new(&CodecOptions::default());
    let mut reader = Cursor::new(&data);
    encoder.feed_data(&mut reader).unwrap();
    encoder.process_chunks().unwrap();
    
    let mut middle_out_full = Vec::new();
    encoder.stream_middle_out(&mut middle_out_full, None).unwrap();
    
    // Compare with traditional static (would need to use regular compress_stream)
    // For now, just verify middle-out works
    assert!(middle_out_full.len() > 0);
    
    println!("✓ Middle-out encoding produces {} bytes for {} byte input ({:.1}% ratio)",
             middle_out_full.len(), data.len(),
             middle_out_full.len() as f64 / data.len() as f64 * 100.0);
}

