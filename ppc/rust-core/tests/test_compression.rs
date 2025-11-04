use ppc_core::{compress_stream, decompress_stream, CodecOptions};
use std::io::Write;

fn get_compression_ratio(original: &[u8], compressed: &[u8]) -> f64 {
    compressed.len() as f64 / original.len() as f64
}

#[test]
fn test_compression_ratios() {
    let test_cases = vec![
        ("highly repetitive", vec![42u8; 10000]),
        ("low entropy", b"aaaaaaaaaaaaaaaaaaaa".repeat(500)),
        ("medium entropy", {
            let mut v = Vec::new();
            for i in 0..1000 {
                v.push((i % 256) as u8);
            }
            v
        }),
        ("text", {
            let text = "The quick brown fox jumps over the lazy dog. ";
            text.repeat(100).into_bytes()
        }),
    ];
    
    println!("\n=== Compression Ratio Tests ===\n");
    
    for (name, data) in test_cases {
        let mut enc = Vec::new();
        let mut rd: &[u8] = &data;
        compress_stream(&mut rd, &mut enc, &CodecOptions::default()).unwrap();

        let ratio = get_compression_ratio(&data, &enc);
        
        let mut dec = Vec::new();
        let mut er: &[u8] = &enc;
        decompress_stream(&mut er, &mut dec, &CodecOptions::default()).unwrap();
        
        assert_eq!(data, dec, "Roundtrip failed for: {}", name);
        
        println!("{}:", name);
        println!("  Original: {} bytes", data.len());
        println!("  Compressed: {} bytes", enc.len());
        println!("  Ratio: {:.2}% ({:.3}x)", ratio * 100.0, ratio);
        println!();
    }
}

#[test]
fn test_compression_verification() {
    // Test that we actually compress (at least for highly repetitive data)
    let repetitive = vec![0u8; 5000];
    let mut enc = Vec::new();
    let mut rd: &[u8] = &repetitive;
    compress_stream(&mut rd, &mut enc, &CodecOptions::default()).unwrap();
    
    let ratio = enc.len() as f64 / repetitive.len() as f64;
    println!("Repetitive data compression: {} bytes -> {} bytes ({:.2}%)", 
             repetitive.len(), enc.len(), ratio * 100.0);
    
    // For repetitive data, should compress significantly
    // Allow some overhead, but should be much better than 100%
    assert!(ratio < 0.5, "Should compress repetitive data significantly, got ratio {}", ratio);
    
    // Verify it decompresses correctly
    let mut dec = Vec::new();
    let mut er: &[u8] = &enc;
    decompress_stream(&mut er, &mut dec, &CodecOptions::default()).unwrap();
    assert_eq!(repetitive, dec);
}

#[test]
fn test_various_data_types() {
    println!("\n=== Testing Various Data Types ===\n");
    
    let test_cases = vec![
        ("all zeros", vec![0u8; 2048]),
        ("all ones", vec![1u8; 2048]),
        ("incrementing", (0u8..=255u8).cycle().take(2048).collect::<Vec<u8>>()),
        ("decrementing", (0u8..=255u8).rev().cycle().take(2048).collect::<Vec<u8>>()),
        ("alternating", (0..2048).map(|i| (i % 2) as u8).collect::<Vec<u8>>()),
    ];
    
    for (name, data) in test_cases {
        let mut enc = Vec::new();
        let mut rd: &[u8] = &data;
        compress_stream(&mut rd, &mut enc, &CodecOptions::default()).unwrap();

        let ratio = get_compression_ratio(&data, &enc);
        
        let mut dec = Vec::new();
        let mut er: &[u8] = &enc;
        decompress_stream(&mut er, &mut dec, &CodecOptions::default()).unwrap();
        
        assert_eq!(data, dec, "Roundtrip failed for: {}", name);
        
        println!("{}: {} bytes -> {} bytes ({:.2}%)", 
                 name, data.len(), enc.len(), ratio * 100.0);
    }
}

#[test]
fn test_real_world_like_data() {
    println!("\n=== Real-World-Like Data ===\n");
    
    // Simulate log file (repetitive headers + varying data)
    let mut log_data = Vec::new();
    for i in 0..100 {
        write!(log_data, "[2024-01-01 12:34:{:02}] INFO: Request {} processed\n", i % 60, i).unwrap();
    }
    
    // Simulate JSON-like data
    let mut json_data = Vec::new();
    for i in 0..50 {
        write!(json_data, r#"{{"id":{},"name":"user{}","active":true}},"#, i, i).unwrap();
    }
    
    let test_cases = vec![
        ("log file", log_data),
        ("JSON data", json_data),
    ];
    
    for (name, data) in test_cases {
        let mut enc = Vec::new();
        let mut rd: &[u8] = &data;
        compress_stream(&mut rd, &mut enc, &CodecOptions::default()).unwrap();

        let ratio = get_compression_ratio(&data, &enc);
        
        let mut dec = Vec::new();
        let mut er: &[u8] = &enc;
        decompress_stream(&mut er, &mut dec, &CodecOptions::default()).unwrap();
        
        assert_eq!(data, dec, "Roundtrip failed for: {}", name);
        
        println!("{}: {} bytes -> {} bytes ({:.2}%)", 
                 name, data.len(), enc.len(), ratio * 100.0);
        
        // For structured data, should compress reasonably
        if ratio > 1.0 {
            println!("  ⚠ Expansion occurred (may be normal for small/random data)");
        }
    }
}

