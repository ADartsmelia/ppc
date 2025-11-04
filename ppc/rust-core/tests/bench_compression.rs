use ppc_core::{compress_stream, decompress_stream, CodecOptions};
use std::time::Instant;

#[test]
#[ignore] // Only run when explicitly requested
fn bench_compression_speed() {
    let sizes = vec![1024, 10 * 1024, 100 * 1024, 1024 * 1024];
    
    println!("\n=== Compression Speed Benchmarks ===\n");
    
    for size in sizes {
        // Generate test data
        let data: Vec<u8> = (0..size).map(|i| ((i * 17) % 256) as u8).collect();
        
        // Compression
        let start = Instant::now();
        let mut enc = Vec::new();
        let mut rd: &[u8] = &data;
        compress_stream(&mut rd, &mut enc, &CodecOptions::default()).unwrap();
        let compress_time = start.elapsed();
        
        // Decompression
        let start = Instant::now();
        let mut dec = Vec::new();
        let mut er: &[u8] = &enc;
        decompress_stream(&mut er, &mut dec, &CodecOptions::default()).unwrap();
        let decompress_time = start.elapsed();
        
        let ratio = enc.len() as f64 / data.len() as f64;
        let comp_speed = (data.len() as f64 / 1024.0 / 1024.0) / compress_time.as_secs_f64();
        let decomp_speed = (data.len() as f64 / 1024.0 / 1024.0) / decompress_time.as_secs_f64();
        
        println!("Size: {} bytes", size);
        println!("  Compressed: {} bytes ({:.2}%)", enc.len(), ratio * 100.0);
        println!("  Compress: {:.2} MB/s ({:?})", comp_speed, compress_time);
        println!("  Decompress: {:.2} MB/s ({:?})", decomp_speed, decompress_time);
        println!();
        
        assert_eq!(data, dec);
    }
}

#[test]
fn compare_codec_selection() {
    println!("\n=== Codec Selection Analysis ===\n");
    
    let test_cases = vec![
        ("low entropy", vec![65u8; 5000]),
        ("high entropy", {
            let mut v = Vec::new();
            for i in 0..5000 {
                v.push((i * 7919) as u8); // pseudo-random
            }
            v
        }),
        ("mixed", {
            let mut v = Vec::new();
            for i in 0..5000 {
                if i % 10 == 0 {
                    v.push(0u8);
                } else {
                    v.push((i % 256) as u8);
                }
            }
            v
        }),
    ];
    
    for (name, data) in test_cases {
        let mut enc = Vec::new();
        let mut rd: &[u8] = &data;
        compress_stream(&mut rd, &mut enc, &CodecOptions::default()).unwrap();
        
        // Check which codec was used
        let codec = if enc.len() >= 9 { enc[8] } else { 255 };
        let codec_name = match codec {
            0 => "static",
            1 => "middle-out",
            _ => "unknown",
        };
        
        let ratio = enc.len() as f64 / data.len() as f64;
        
        println!("{}: {} bytes -> {} bytes ({:.2}%) [codec: {}]", 
                 name, data.len(), enc.len(), ratio * 100.0, codec_name);
    }
}

