use std::io::Cursor;
use std::time::Instant;
use ppc_core::{CodecOptions, compress_stream, streaming::*};

/// Compare middle-out streaming vs traditional static codec
struct ComparisonResult {
    data_size: usize,
    
    // Traditional (static codec)
    static_size: usize,
    static_time: f64,
    
    // Middle-out streaming at different priorities
    middle_p0_size: usize,
    middle_p0_time: f64,
    middle_p1_size: usize,
    middle_p1_time: f64,
    middle_p2_size: usize,
    middle_p2_time: f64,
    middle_full_size: usize,
    middle_full_time: f64,
    
    // Metrics
    static_ratio: f64,
    middle_p0_ratio: f64,
    middle_full_ratio: f64,
    latency_improvement: f64,  // % improvement for P0 vs full
}

fn compare_codecs(data: &[u8]) -> ComparisonResult {
    let options = CodecOptions::default();
    
    // 1. Traditional static codec (full encode)
    let start = Instant::now();
    let mut static_enc = Vec::new();
    let mut reader = Cursor::new(data);
    compress_stream(&mut reader, &mut static_enc, &options).unwrap();
    let static_time = start.elapsed().as_secs_f64();
    
    // Extract static codec size (if we can parse the format)
    // For now, use full size
    let static_size = static_enc.len();
    
    // 2. Middle-out streaming at different priority levels
    let mut encoder = MiddleOutStreamingEncoder::new(&options);
    let mut reader = Cursor::new(data);
    encoder.feed_data(&mut reader).unwrap();
    encoder.process_chunks().unwrap();
    
    // Priority 0 (pivot only)
    let start = Instant::now();
    let mut middle_p0 = Vec::new();
    encoder.stream_middle_out(&mut middle_p0, Some(0)).unwrap();
    let middle_p0_time = start.elapsed().as_secs_f64();
    
    // Priority 1
    let start = Instant::now();
    let mut encoder = MiddleOutStreamingEncoder::new(&options);
    let mut reader = Cursor::new(data);
    encoder.feed_data(&mut reader).unwrap();
    encoder.process_chunks().unwrap();
    let mut middle_p1 = Vec::new();
    encoder.stream_middle_out(&mut middle_p1, Some(1)).unwrap();
    let middle_p1_time = start.elapsed().as_secs_f64();
    
    // Priority 2
    let start = Instant::now();
    let mut encoder = MiddleOutStreamingEncoder::new(&options);
    let mut reader = Cursor::new(data);
    encoder.feed_data(&mut reader).unwrap();
    encoder.process_chunks().unwrap();
    let mut middle_p2 = Vec::new();
    encoder.stream_middle_out(&mut middle_p2, Some(2)).unwrap();
    let middle_p2_time = start.elapsed().as_secs_f64();
    
    // Full (all priorities)
    let start = Instant::now();
    let mut encoder = MiddleOutStreamingEncoder::new(&options);
    let mut reader = Cursor::new(data);
    encoder.feed_data(&mut reader).unwrap();
    encoder.process_chunks().unwrap();
    let mut middle_full = Vec::new();
    encoder.stream_middle_out(&mut middle_full, None).unwrap();
    let middle_full_time = start.elapsed().as_secs_f64();
    
    let data_size = data.len();
    let static_ratio = static_size as f64 / data_size as f64;
    let middle_p0_ratio = middle_p0.len() as f64 / data_size as f64;
    let middle_full_ratio = middle_full.len() as f64 / data_size as f64;
    let latency_improvement = ((middle_full.len() as f64 - middle_p0.len() as f64) / middle_full.len() as f64) * 100.0;
    
    ComparisonResult {
        data_size,
        static_size,
        static_time,
        middle_p0_size: middle_p0.len(),
        middle_p0_time,
        middle_p1_size: middle_p1.len(),
        middle_p1_time,
        middle_p2_size: middle_p2.len(),
        middle_p2_time,
        middle_full_size: middle_full.len(),
        middle_full_time,
        static_ratio,
        middle_p0_ratio,
        middle_full_ratio,
        latency_improvement,
    }
}

fn main() {
    println!("=== Middle-Out Streaming vs Traditional Codec Evaluation ===\n");
    
    // Test with different data types
    let test_cases = vec![
        ("Text-like", {
            let text = "The quick brown fox jumps over the lazy dog. ".repeat(100);
            text.into_bytes()
        }),
        ("Repetitive", vec![42u8; 50000]),
        ("Mixed", {
            let mut v = Vec::new();
            for i in 0..10000 {
                if i % 10 == 0 {
                    v.push(0u8);
                } else {
                    v.push((i % 256) as u8);
                }
            }
            v
        }),
        ("Random-like", {
            (0..50000).map(|i| ((i * 7919) % 256) as u8).collect()
        }),
    ];
    
    println!("{:-<100}", "");
    println!("{:<20} {:>12} {:>12} {:>12} {:>12} {:>12} {:>12}", 
             "Data Type", "Size", "Static", "MO P0", "MO P1", "MO P2", "MO Full");
    println!("{:-<100}", "");
    
    for (name, data) in test_cases {
        let result = compare_codecs(&data);
        
        println!("{:<20} {:>12} {:>12.2} {:>12.2} {:>12.2} {:>12.2} {:>12.2}",
                 name,
                 format!("{} KB", result.data_size / 1024),
                 format!("{:.1}%", result.static_ratio * 100.0),
                 format!("{:.1}%", result.middle_p0_ratio * 100.0),
                 format!("{:.1}%", result.middle_p1_size as f64 / result.data_size as f64 * 100.0),
                 format!("{:.1}%", result.middle_p2_size as f64 / result.data_size as f64 * 100.0),
                 format!("{:.1}%", result.middle_full_ratio * 100.0));
    }
    
    println!("{:-<100}", "");
    println!("\n=== Latency Analysis ===\n");
    
    // Analyze one case in detail
    let text_data = "The quick brown fox jumps over the lazy dog. ".repeat(100).into_bytes();
    let result = compare_codecs(&text_data);
    
    println!("Data: {} KB", text_data.len() / 1024);
    println!("\nCompression Ratios:");
    println!("  Traditional (Static): {:.2}% ({:.2}x)", result.static_ratio * 100.0, result.static_ratio);
    println!("  Middle-Out P0 (Pivot): {:.2}% ({:.2}x)", result.middle_p0_ratio * 100.0, result.middle_p0_ratio);
    println!("  Middle-Out Full: {:.2}% ({:.2}x)", result.middle_full_ratio * 100.0, result.middle_full_ratio);
    
    println!("\nLatency Improvements (P0 vs Full):");
    println!("  Size reduction: {:.1}%", 
             ((result.middle_full_size - result.middle_p0_size) as f64 / result.middle_full_size as f64) * 100.0);
    println!("  Time reduction: {:.1}%", 
             ((result.middle_full_time - result.middle_p0_time) / result.middle_full_time) * 100.0);
    
    println!("\nProgressive Enhancement:");
    println!("  P0 → P1: +{:.1} KB ({:.1}% of full)", 
             (result.middle_p1_size - result.middle_p0_size) as f64 / 1024.0,
             ((result.middle_p1_size - result.middle_p0_size) as f64 / result.middle_full_size as f64) * 100.0);
    println!("  P1 → P2: +{:.1} KB ({:.1}% of full)", 
             (result.middle_p2_size - result.middle_p1_size) as f64 / 1024.0,
             ((result.middle_p2_size - result.middle_p1_size) as f64 / result.middle_full_size as f64) * 100.0);
    println!("  P2 → Full: +{:.1} KB ({:.1}% of full)", 
             (result.middle_full_size - result.middle_p2_size) as f64 / 1024.0,
             ((result.middle_full_size - result.middle_p2_size) as f64 / result.middle_full_size as f64) * 100.0);
    
    println!("\n✓ Evaluation complete!");
}

