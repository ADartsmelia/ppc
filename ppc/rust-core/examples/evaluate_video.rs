use std::fs::File;
use std::io::Cursor;
use std::time::Instant;
use anyhow::Result;
use ppc_core::{CodecOptions, compress_stream, streaming::*};
use ppc_core::media::{extract_media_bytes, MediaAnalyzer};

struct VideoEvaluationResult {
    filename: String,
    file_size: usize,
    
    // Traditional static codec
    static_compressed_size: usize,
    static_ratio: f64,
    static_encode_time: f64,
    
    // Middle-out streaming at priorities
    middle_p0_size: usize,
    middle_p0_ratio: f64,
    middle_p0_time: f64,
    middle_full_size: usize,
    middle_full_ratio: f64,
    middle_full_time: f64,
    
    // Metrics
    latency_improvement: f64,
    pivot_regions: usize,
}

fn evaluate_video_file(file_path: &str) -> Result<VideoEvaluationResult> {
    println!("Evaluating: {}", file_path);
    
    // Read video/audio file
    let mut file = File::open(file_path)?;
    let data = extract_media_bytes(&mut file)?;
    let file_size = data.len();
    
    // Analyze media structure
    let analyzer = MediaAnalyzer::from_bytes(&data);
    let pivot_regions = analyzer.analyze_entropy_regions(&data);
    
    println!("  File size: {} MB", file_size / (1024 * 1024));
    println!("  Estimated frames/chunks: {}", analyzer.frame_count);
    println!("  High-entropy regions: {}", pivot_regions.len());
    
    let options = CodecOptions::default();
    
    // 1. Traditional static codec
    let start = Instant::now();
    let mut static_output = Vec::new();
    let mut reader = Cursor::new(&data);
    compress_stream(&mut reader, &mut static_output, &options)?;
    let static_time = start.elapsed().as_secs_f64();
    let static_ratio = static_output.len() as f64 / file_size as f64;
    
    // 2. Middle-out streaming P0 (pivot only)
    let start = Instant::now();
    let mut encoder = MiddleOutStreamingEncoder::new(&options);
    let mut reader = Cursor::new(&data);
    encoder.feed_data(&mut reader)?;
    encoder.process_chunks()?;
    let mut middle_p0 = Vec::new();
    encoder.stream_middle_out(&mut middle_p0, Some(0))?;
    let middle_p0_time = start.elapsed().as_secs_f64();
    let middle_p0_ratio = middle_p0.len() as f64 / file_size as f64;
    
    // 3. Middle-out full quality
    let start = Instant::now();
    let mut encoder = MiddleOutStreamingEncoder::new(&options);
    let mut reader = Cursor::new(&data);
    encoder.feed_data(&mut reader)?;
    encoder.process_chunks()?;
    let mut middle_full = Vec::new();
    encoder.stream_middle_out(&mut middle_full, None)?;
    let middle_full_time = start.elapsed().as_secs_f64();
    let middle_full_ratio = middle_full.len() as f64 / file_size as f64;
    
    let latency_improvement = ((middle_full.len() as f64 - middle_p0.len() as f64) / middle_full.len() as f64) * 100.0;
    
    Ok(VideoEvaluationResult {
        filename: file_path.to_string(),
        file_size,
        static_compressed_size: static_output.len(),
        static_ratio,
        static_encode_time: static_time,
        middle_p0_size: middle_p0.len(),
        middle_p0_ratio,
        middle_p0_time,
        middle_full_size: middle_full.len(),
        middle_full_ratio,
        middle_full_time,
        latency_improvement,
        pivot_regions: pivot_regions.len(),
    })
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    
    if args.len() < 2 {
        eprintln!("Usage: {} <video_file> [video_file2 ...]", args[0]);
        eprintln!("\nEvaluates middle-out streaming on video/audio files.");
        eprintln!("Supports any video format (MP4, AVI, MKV, etc.) and audio files.");
        std::process::exit(1);
    }
    
    println!("=== Video/Audio Streaming Evaluation ===\n");
    println!("Evaluating middle-out streaming on {} file(s)...\n", args.len() - 1);
    
    let mut results = Vec::new();
    
    for file_path in args.iter().skip(1) {
        match evaluate_video_file(file_path) {
            Ok(result) => {
                results.push(result);
                println!("  ✓ Completed\n");
            }
            Err(e) => {
                eprintln!("  ✗ Error: {}\n", e);
            }
        }
    }
    
    if results.is_empty() {
        eprintln!("No files successfully evaluated.");
        return Ok(());
    }
    
    // Summary table
    println!("\n{:=<120}", "");
    println!("EVALUATION RESULTS");
    println!("{:=<120}", "");
    println!();
    
    println!("{:<40} {:>12} {:>12} {:>12} {:>12} {:>12}", 
             "File", "Size (MB)", "Static %", "MO P0 %", "MO Full %", "Latency Imp");
    println!("{:-<120}", "");
    
    for result in &results {
        let name = std::path::Path::new(&result.filename)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(&result.filename);
        let name_display = if name.len() > 38 { &name[..38] } else { name };
        
        println!("{:<40} {:>11.1} {:>11.1} {:>11.2} {:>11.1} {:>11.1}%",
                 name_display,
                 result.file_size as f64 / (1024.0 * 1024.0),
                 result.static_ratio * 100.0,
                 result.middle_p0_ratio * 100.0,
                 result.middle_full_ratio * 100.0,
                 result.latency_improvement);
    }
    
    println!("{:-<120}", "");
    
    // Detailed analysis for first file
    if let Some(result) = results.first() {
        println!("\n=== Detailed Analysis: {} ===\n", 
                 std::path::Path::new(&result.filename).file_name().unwrap().to_str().unwrap());
        
        println!("File Statistics:");
        println!("  Total size: {:.2} MB", result.file_size as f64 / (1024.0 * 1024.0));
        println!("  Estimated chunks: {}", result.pivot_regions);
        println!("\nCompression Performance:");
        println!("  Static Codec:     {:.2} MB ({:.1}%) in {:.3}s", 
                 result.static_compressed_size as f64 / (1024.0 * 1024.0),
                 result.static_ratio * 100.0,
                 result.static_encode_time);
        println!("  Middle-Out P0:     {:.2} MB ({:.2}%) in {:.3}s", 
                 result.middle_p0_size as f64 / (1024.0 * 1024.0),
                 result.middle_p0_ratio * 100.0,
                 result.middle_p0_time);
        println!("  Middle-Out Full:   {:.2} MB ({:.1}%) in {:.3}s", 
                 result.middle_full_size as f64 / (1024.0 * 1024.0),
                 result.middle_full_ratio * 100.0,
                 result.middle_full_time);
        
        println!("\nStreaming Advantages:");
        println!("  Initial data (P0): {:.2} MB vs {:.2} MB full", 
                 result.middle_p0_size as f64 / (1024.0 * 1024.0),
                 result.middle_full_size as f64 / (1024.0 * 1024.0));
        println!("  Latency reduction: {:.1}%", result.latency_improvement);
        println!("  Time to first byte: {:.1}ms (P0) vs {:.1}ms (full)", 
                 result.middle_p0_time * 1000.0,
                 result.middle_full_time * 1000.0);
        
        println!("\n✓ Evaluation complete!");
    }
    
    Ok(())
}

