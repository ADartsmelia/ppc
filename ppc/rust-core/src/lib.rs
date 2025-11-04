use std::io::{Read, Write};

use anyhow::{anyhow, Context, Result};

pub mod chunking;
pub mod transforms;
pub mod range_coder;
pub mod bidir;
pub mod fallback;
pub mod neural;
pub mod streaming;
pub mod media;
pub mod web_streaming;

#[derive(Debug, Clone)]
pub struct CodecOptions {
    pub chunk_size_target: usize,
}

impl Default for CodecOptions {
    fn default() -> Self {
        Self { chunk_size_target: 256 * 1024 }
    }
}

const MAGIC: &[u8; 4] = b"PPC\x01";

const CODEC_STATIC_ZERO: u8 = 0;
const CODEC_MIDDLE_OUT: u8 = 1;
const CODEC_NEURAL: u8 = 2;

// Version 1: Initial MVP
const FORMAT_VERSION: u16 = 1;

fn estimate_bits_static(slice: &[u8]) -> f64 {
    let mut freqs = [1u32; 256];
    for &x in slice { freqs[x as usize] = freqs[x as usize].saturating_add(1); }
    let total: f64 = freqs.iter().map(|&f| f as f64).sum();
    let mut bits = 0.0;
    for &x in slice {
        let p = (freqs[x as usize] as f64) / total;
        bits += -p.log2(); // proxy; not exact since counts change
    }
    bits
}

fn estimate_bits_middle_out(slice: &[u8]) -> f64 {
    if slice.is_empty() { return 0.0; }
    let pivot = bidir::select_pivot_by_entropy(slice).pivot_index;
    let order = bidir::middle_out_order(slice.len(), pivot);
    let win = 128usize;
    let mut known = vec![false; slice.len()];
    let mut bits = 0.0;
    for &idx in &order {
        let left = {
            let mut v = Vec::new();
            let mut i = idx;
            while i > 0 && v.len() < win { let j = i - 1; if known[j] { v.push(slice[j]); } i -= 1; }
            v.reverse();
            v
        };
        let right = {
            let mut v = Vec::new();
            let mut i = idx + 1;
            while i < slice.len() && v.len() < win { if known[i] { v.push(slice[i]); } i += 1; }
            v
        };
        let left_counts = bidir::estimate_probs_from_context(&left, &[], 2, win);
        let right_counts = bidir::estimate_probs_from_context(&[], &right, 2, win);
        let merged = bidir::merge_predictions(&left_counts, &right_counts);
        let total: f64 = merged.iter().map(|&c| c as f64).sum();
        let p = (merged[slice[idx] as usize] as f64) / total;
        bits += -p.max(1e-9).log2();
        known[idx] = true;
    }
    bits
}

pub fn compress_stream<R: Read, W: Write>(input: &mut R, output: &mut W, options: &CodecOptions) -> Result<()> {
    let mut buffer = Vec::new();
    input.read_to_end(&mut buffer)?;

    let cfg = chunking::ChunkerConfig {
        min_size: options.chunk_size_target / 4,
        avg_size: options.chunk_size_target,
        max_size: options.chunk_size_target * 4,
        window_size: 48,
        base: 257,
        modulus: u64::MAX,
    };

    let boundaries = chunking::find_boundaries(&buffer, &cfg)?;
    log::debug!("chunk boundaries computed: {}", boundaries.len());

    // Header: magic + version + flags + chunk count
    output.write_all(MAGIC)?;
    output.write_all(&FORMAT_VERSION.to_le_bytes())?;
    let flags: u16 = 0; // No special flags yet
    output.write_all(&flags.to_le_bytes())?;
    let chunk_count = boundaries.len() as u32;
    output.write_all(&chunk_count.to_le_bytes())?;

    for b in &boundaries {
        let slice = &buffer[b.start..b.end];
        // Heuristic choose between middle-out and static zero-order
        let bits_static = estimate_bits_static(slice);
        let bits_middle = estimate_bits_middle_out(slice);
        let codec = if bits_middle + 1.0 < bits_static { CODEC_MIDDLE_OUT } else { CODEC_STATIC_ZERO };
        output.write_all(&[codec])?;
        match codec {
            CODEC_STATIC_ZERO => {
                let mut freqs = [0u32; 256];
                for &x in slice { freqs[x as usize] = freqs[x as usize].saturating_add(1); }
                for f in freqs.iter_mut() { if *f == 0 { *f = 1; } }
                let encoded = range_coder::encode_bytes(slice, &freqs)?;
                let uncompressed_len = slice.len() as u32;
                output.write_all(&uncompressed_len.to_le_bytes())?;
                for &f in &freqs { output.write_all(&f.to_le_bytes())?; }
                let enc_len = encoded.len() as u32;
                output.write_all(&enc_len.to_le_bytes())?;
                output.write_all(&encoded)?;
            }
            CODEC_MIDDLE_OUT => {
                let pivot = bidir::select_pivot_by_entropy(slice).pivot_index as u32;
                output.write_all(&pivot.to_le_bytes())?;
                let mut enc = range_coder::RangeEncoder::new();
                let order = bidir::middle_out_order(slice.len(), pivot as usize);
                let win = 128usize;
                let mut known = vec![false; slice.len()];
                for &idx in &order {
                    let left = {
                        let mut v = Vec::new();
                        let mut i = idx;
                        while i > 0 && v.len() < win { let j = i - 1; if known[j] { v.push(slice[j]); } i -= 1; }
                        v.reverse();
                        v
                    };
                    let right = {
                        let mut v = Vec::new();
                        let mut i = idx + 1;
                        while i < slice.len() && v.len() < win { if known[i] { v.push(slice[i]); } i += 1; }
                        v
                    };
                    let left_counts = bidir::estimate_probs_from_context(&left, &[], 2, win);
                    let right_counts = bidir::estimate_probs_from_context(&[], &right, 2, win);
                    let merged = bidir::merge_predictions(&left_counts, &right_counts);
                    let (cdf, total) = range_coder::build_cdf(&merged, 1 << 20);
                    let sym = slice[idx];
                    let (lo, hi) = cdf[sym as usize];
                    enc.encode_symbol(lo, hi, total);
                    known[idx] = true;
                }
                let payload = enc.finish();
                let enc_len = payload.len() as u32;
                output.write_all(&(slice.len() as u32).to_le_bytes())?;
                output.write_all(&enc_len.to_le_bytes())?;
                output.write_all(&payload)?;
            }
            _ => return Err(anyhow!("unknown codec")),
        }
    }

    Ok(())
}

pub fn decompress_stream<R: Read, W: Write>(input: &mut R, output: &mut W, _options: &CodecOptions) -> Result<()> {
    let mut magic = [0u8; 4];
    input.read_exact(&mut magic).context("reading magic")?;
    if &magic != MAGIC { return Err(anyhow!("invalid magic")); }
    
    // Read version (may not exist in old files)
    let mut ver_buf = [0u8; 2];
    if input.read_exact(&mut ver_buf).is_ok() {
        let version = u16::from_le_bytes(ver_buf);
        if version > FORMAT_VERSION {
            return Err(anyhow!("unsupported format version {}", version));
        }
        // Read flags (skip for now)
        let mut flags_buf = [0u8; 2];
        let _ = input.read_exact(&mut flags_buf);
    }
    
    let mut cc = [0u8; 4];
    input.read_exact(&mut cc)?;
    let chunk_count = u32::from_le_bytes(cc) as usize;

    for _ in 0..chunk_count {
        let mut codec_buf = [0u8; 1];
        input.read_exact(&mut codec_buf)?;
        let codec = codec_buf[0];
        match codec {
            CODEC_STATIC_ZERO => {
                let mut len_buf = [0u8; 4];
                input.read_exact(&mut len_buf)?;
                let uncompressed_len = u32::from_le_bytes(len_buf) as usize;
                let mut freqs = [0u8; 4 * 256];
                input.read_exact(&mut freqs)?;
                let mut freq_arr = [0u32; 256];
                for i in 0..256 { let off = i * 4; freq_arr[i] = u32::from_le_bytes([freqs[off], freqs[off+1], freqs[off+2], freqs[off+3]]); }
                let mut elen = [0u8; 4];
                input.read_exact(&mut elen)?;
                let enc_len = u32::from_le_bytes(elen) as usize;
                let mut enc_buf = vec![0u8; enc_len];
                input.read_exact(&mut enc_buf)?;
                let decoded = range_coder::decode_bytes(&enc_buf, uncompressed_len, &freq_arr)?;
                output.write_all(&decoded)?;
            }
            CODEC_MIDDLE_OUT => {
                // Read pivot, lengths, payload, then decode middle-out
                let mut piv_buf = [0u8; 4];
                input.read_exact(&mut piv_buf)?;
                let pivot = u32::from_le_bytes(piv_buf) as usize;
                let mut len_buf = [0u8; 4];
                input.read_exact(&mut len_buf)?;
                let uncompressed_len = u32::from_le_bytes(len_buf) as usize;
                let mut elen = [0u8; 4];
                input.read_exact(&mut elen)?;
                let enc_len = u32::from_le_bytes(elen) as usize;
                let mut enc_buf = vec![0u8; enc_len];
                input.read_exact(&mut enc_buf)?;

                let order = bidir::middle_out_order(uncompressed_len, pivot);
                let win = 128usize;
                let mut dec = range_coder::RangeDecoder::new(&enc_buf);
                let mut out_buf = vec![0u8; uncompressed_len];
                let mut known = vec![false; uncompressed_len];
                for &idx in &order {
                    let left = {
                        let mut v = Vec::new();
                        let mut i = idx;
                        while i > 0 && v.len() < win { let j = i - 1; if known[j] { v.push(out_buf[j]); } i -= 1; }
                        v.reverse();
                        v
                    };
                    let right = {
                        let mut v = Vec::new();
                        let mut i = idx + 1;
                        while i < out_buf.len() && v.len() < win { if known[i] { v.push(out_buf[i]); } i += 1; }
                        v
                    };
                    let left_counts = bidir::estimate_probs_from_context(&left, &[], 2, win);
                    let right_counts = bidir::estimate_probs_from_context(&[], &right, 2, win);
                    let merged = bidir::merge_predictions(&left_counts, &right_counts);
                    let (cdf, total) = range_coder::build_cdf(&merged, 1 << 20);
                    let sym = dec.decode_symbol(&cdf, total);
                    out_buf[idx] = sym;
                    known[idx] = true;
                }
                output.write_all(&out_buf)?;
            }
            _ => return Err(anyhow!("unknown codec")),
        }
    }

    Ok(())
}
