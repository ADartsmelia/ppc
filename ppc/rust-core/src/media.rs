use std::io::Read;
use anyhow::Result;

/// Extract raw bytes from video/audio file for compression evaluation
pub fn extract_media_bytes<R: Read>(reader: &mut R) -> Result<Vec<u8>> {
    let mut buffer = Vec::new();
    reader.read_to_end(&mut buffer)?;
    Ok(buffer)
}

/// Analyze video/audio file structure for streaming evaluation
pub struct MediaAnalyzer {
    pub frame_sizes: Vec<usize>,
    pub total_size: usize,
    pub frame_count: usize,
}

impl MediaAnalyzer {
    pub fn from_bytes(data: &[u8]) -> Self {
        // Simple heuristic: treat large chunks as potential frames
        // In practice, would use actual video decoder
        let chunk_size = 1024 * 1024; // 1MB chunks as potential frames
        let frame_sizes: Vec<usize> = data.chunks(chunk_size)
            .map(|chunk| chunk.len())
            .collect();
        let frame_count = frame_sizes.len();
        
        Self {
            frame_sizes,
            total_size: data.len(),
            frame_count,
        }
    }
    
    pub fn analyze_entropy_regions(&self, data: &[u8]) -> Vec<(usize, f64)> {
        // Find high-entropy regions (potential pivot points for video frames)
        let window_size = 4096;
        let mut regions = Vec::new();
        
        for (i, chunk) in data.chunks(window_size).enumerate() {
            let entropy = calculate_local_entropy(chunk);
            if entropy > 7.0 { // High entropy threshold
                regions.push((i * window_size, entropy));
            }
        }
        
        regions
    }
}

fn calculate_local_entropy(data: &[u8]) -> f64 {
    if data.is_empty() {
        return 0.0;
    }
    
    let mut freq = [0u32; 256];
    for &b in data {
        freq[b as usize] += 1;
    }
    
    let n = data.len() as f64;
    let mut entropy = 0.0;
    for &count in freq.iter().filter(|&&c| c > 0) {
        let p = count as f64 / n;
        entropy -= p * p.log2();
    }
    
    entropy
}

