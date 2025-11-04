pub struct PivotSelectionResult {
    pub pivot_index: usize,
}

pub fn select_pivot_by_entropy(chunk: &[u8]) -> PivotSelectionResult {
    let w = 64usize;
    if chunk.len() <= w * 2 { return PivotSelectionResult { pivot_index: chunk.len() / 2 }; }
    let mut best = 0usize;
    let mut best_h = -1.0f64;
    for i in w..(chunk.len() - w) {
        let h = local_entropy(&chunk[i - w..i + w]);
        if h > best_h { best_h = h; best = i; }
    }
    PivotSelectionResult { pivot_index: best }
}

fn local_entropy(win: &[u8]) -> f64 {
    let mut freq = [0u32; 256];
    for &b in win { freq[b as usize] += 1; }
    let n = win.len() as f64;
    let mut h = 0.0;
    for f in freq.iter().copied().filter(|&f| f > 0) {
        let p = f as f64 / n;
        h -= p * p.log2();
    }
    h
}

pub fn middle_out_order(len: usize, pivot: usize) -> Vec<usize> {
    let mut order = Vec::with_capacity(len);
    order.push(pivot);
    let mut k = 1usize;
    while order.len() < len {
        if pivot >= k { order.push(pivot - k); }
        if pivot + k < len { order.push(pivot + k); }
        k += 1;
    }
    order
}

pub fn estimate_probs_from_context(left: &[u8], right: &[u8], order: usize, window: usize) -> [u32; 256] {
    // Simple n-gram style counts: last `order`-gram from left, and symmetric from right (reversed)
    let mut counts = [1u32; 256]; // add-one smoothing
    let lc = left.len();
    let rc = right.len();
    // Left context contributions
    let l_start = lc.saturating_sub(window);
    for &b in &left[l_start..] { counts[b as usize] = counts[b as usize].saturating_add(1); }
    // Right context contributions
    let r_end = rc.min(window);
    for &b in &right[..r_end] { counts[b as usize] = counts[b as usize].saturating_add(1); }
    // Lightweight order boosting: if we have an exact previous symbol, upweight
    if order > 0 && lc > 0 { counts[left[lc - 1] as usize] = counts[left[lc - 1] as usize].saturating_add(8); }
    if order > 1 && lc > 1 { counts[left[lc - 2] as usize] = counts[left[lc - 2] as usize].saturating_add(4); }
    if order > 0 && rc > 0 { counts[right[0] as usize] = counts[right[0] as usize].saturating_add(8); }
    counts
}

pub fn merge_predictions(left_counts: &[u32; 256], right_counts: &[u32; 256]) -> [u32; 256] {
    let mut out = [0u32; 256];
    for i in 0..256 { 
        // Proper average to avoid losing information: (a + b) / 2, but ensure at least 1
        out[i] = ((left_counts[i] as u64 + right_counts[i] as u64) / 2).max(1) as u32;
    }
    out
}
