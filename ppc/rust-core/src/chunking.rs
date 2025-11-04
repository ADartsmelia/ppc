use anyhow::Result;

pub struct ChunkBoundary {
    pub start: usize,
    pub end: usize,
}

pub struct ChunkerConfig {
    pub min_size: usize,
    pub avg_size: usize,
    pub max_size: usize,
    pub window_size: usize,
    pub base: u64,
    pub modulus: u64,
}

impl Default for ChunkerConfig {
    fn default() -> Self {
        Self {
            min_size: 64 * 1024,
            avg_size: 256 * 1024,
            max_size: 1024 * 1024,
            window_size: 48,
            base: 257,
            modulus: u64::MAX, // 2^64 arithmetic (wrapping)
        }
    }
}

pub fn find_boundaries(data: &[u8], cfg: &ChunkerConfig) -> Result<Vec<ChunkBoundary>> {
    if data.is_empty() {
        return Ok(Vec::new());
    }

    let mut boundaries: Vec<ChunkBoundary> = Vec::new();
    let mut start_idx: usize = 0;

    let mask: usize = cfg.avg_size.saturating_sub(1);
    let window = cfg.window_size;
    let base = cfg.base;

    // Precompute base^(window-1) for rolling hash removal
    let mut base_pow: u64 = 1;
    for _ in 1..window { base_pow = base_pow.wrapping_mul(base); }

    let mut hash: u64 = 0;

    // Initialize rolling hash for the first window in each chunk
    let init_window = |start: usize, hash_ref: &mut u64| {
        *hash_ref = 0;
        let end = (start + window).min(data.len());
        for &b in &data[start..end] {
            *hash_ref = hash_ref.wrapping_mul(base).wrapping_add(b as u64);
        }
    };

    init_window(0, &mut hash);
    let mut i = window.min(data.len());

    while i < data.len() {
        let chunk_len = i - start_idx;
        let at_least_min = chunk_len >= cfg.min_size;
        let at_most_max = chunk_len <= cfg.max_size;
        let breakpoint = at_least_min && at_most_max && ((hash as usize) & mask == 0);

        if breakpoint || chunk_len >= cfg.max_size {
            boundaries.push(ChunkBoundary { start: start_idx, end: i });
            start_idx = i;
            // reset window/hash for new chunk
            let remain = data.len() - start_idx;
            if remain == 0 { break; }
            if remain < window {
                // The rest becomes the final chunk
                boundaries.push(ChunkBoundary { start: start_idx, end: data.len() });
                break;
            }
            init_window(start_idx, &mut hash);
            i = start_idx + window;
            continue;
        }

        // Advance rolling hash by one byte
        if i < data.len() {
            let out_idx = i - window;
            let out_b = data[out_idx] as u64;
            let in_b = data[i] as u64;
            // hash = (hash - out_b * base^(w-1)) * base + in_b
            let removed = out_b.wrapping_mul(base_pow);
            hash = hash.wrapping_sub(removed).wrapping_mul(base).wrapping_add(in_b);
        }
        i += 1;
    }

    // If the last chunk wasn't closed, close it
    if start_idx < data.len() {
        // Avoid duplicate boundary if last push already covered to end
        if boundaries.last().map_or(true, |b| b.end != data.len()) {
            boundaries.push(ChunkBoundary { start: start_idx, end: data.len() });
        }
    }

    Ok(boundaries)
}
