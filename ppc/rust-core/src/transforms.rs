pub fn delta_encode_in_place(buf: &mut [u8]) {
    if buf.is_empty() { return; }
    let mut prev = 0u8;
    for b in buf.iter_mut() {
        let cur = *b;
        *b = cur.wrapping_sub(prev);
        prev = cur;
    }
}

pub fn delta_decode_in_place(buf: &mut [u8]) {
    if buf.is_empty() { return; }
    let mut acc = 0u8;
    for b in buf.iter_mut() {
        acc = acc.wrapping_add(*b);
        *b = acc;
    }
}

// Simple RLE: emit [value, run_len] pairs with sentinel 0 count to represent singletons compactly
// Layout: [value, count] where count in 1..=255 means that many repeats of value
pub fn rle_pack(input: &[u8]) -> Vec<u8> {
    if input.is_empty() { return Vec::new(); }
    let mut out = Vec::with_capacity(input.len());
    let mut i = 0;
    while i < input.len() {
        let v = input[i];
        let mut run = 1usize;
        while i + run < input.len() && input[i + run] == v && run < 255 { run += 1; }
        out.push(v);
        out.push(run as u8);
        i += run;
    }
    out
}

pub fn rle_unpack(input: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut i = 0;
    while i + 1 < input.len() {
        let v = input[i];
        let run = input[i + 1] as usize;
        out.extend(std::iter::repeat(v).take(run.max(1)));
        i += 2;
    }
    out
}

// Heuristic: consider a block numeric-like if bytes change slowly (low first-difference variance)
pub fn looks_numeric_like(buf: &[u8]) -> bool {
    if buf.len() < 64 { return false; }
    let mut sum: i64 = 0;
    let mut sum_sq: i64 = 0;
    let mut prev = buf[0];
    for &b in &buf[1..] {
        let d = (b as i16) - (prev as i16);
        let d = d as i32;
        sum += d as i64;
        sum_sq += (d as i64) * (d as i64);
        prev = b;
    }
    let n = (buf.len() - 1) as i64;
    if n <= 0 { return false; }
    let mean_numer = sum;
    let var_numer = sum_sq * n - mean_numer * mean_numer;
    // low variance threshold (heuristic)
    var_numer >= 0 && var_numer < (n * 50)
}

pub fn rle_gain_estimate(input: &[u8]) -> isize {
    if input.is_empty() { return 0; }
    let mut i = 0;
    let mut out_len = 0usize;
    while i < input.len() {
        let v = input[i];
        let mut run = 1usize;
        while i + run < input.len() && input[i + run] == v && run < 255 { run += 1; }
        out_len += 2; // pair
        i += run;
    }
    out_len as isize - input.len() as isize
}
