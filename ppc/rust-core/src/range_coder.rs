use anyhow::Result;

const TOP: u32 = 0xFFFFFFFF;
const ONE_HALF: u32 = 0x8000_0000;
const ONE_FOURTH: u32 = 0x4000_0000;

pub fn build_cdf(freqs: &[u32], scale_total: u32) -> (Vec<(u32, u32)>, u32) {
    // Build cumulative distribution scaled to scale_total (e.g., 1<<24)
    let sum: u64 = freqs.iter().map(|&f| f as u64).sum();
    if sum == 0 { return (vec![(0, 1); freqs.len()], 1); }
    let mut cdf: Vec<(u32, u32)> = Vec::with_capacity(freqs.len());
    let mut acc: u32 = 0;
    for &f in freqs {
        let scaled = ((f as u64 * scale_total as u64) / sum).max(1) as u32;
        let low = acc;
        let high = acc.saturating_add(scaled);
        cdf.push((low, high));
        acc = high;
    }
    let total = acc.max(1);
    (cdf, total)
}

struct BitWriter {
    out: Vec<u8>,
    byte: u8,
    bits: u8,
}

impl BitWriter {
    fn new() -> Self { Self { out: Vec::new(), byte: 0, bits: 0 } }
    fn put_bit(&mut self, bit: u8) {
        self.byte = (self.byte << 1) | (bit & 1);
        self.bits += 1;
        if self.bits == 8 { self.out.push(self.byte); self.bits = 0; self.byte = 0; }
    }
    fn flush(mut self) -> Vec<u8> {
        if self.bits != 0 { self.byte <<= 8 - self.bits; self.out.push(self.byte); }
        self.out
    }
}

struct BitReader<'a> {
    data: &'a [u8],
    pos: usize,
    byte: u8,
    bits: u8,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self { Self { data, pos: 0, byte: 0, bits: 0 } }
    fn get_bit(&mut self) -> u8 {
        if self.bits == 0 {
            self.byte = if self.pos < self.data.len() { self.data[self.pos] } else { 0 };
            self.pos += 1;
            self.bits = 8;
        }
        let bit = (self.byte & 0x80) >> 7;
        self.byte <<= 1;
        self.bits -= 1;
        bit
    }
}

pub struct RangeEncoder {
    low: u32,
    high: u32,
    pending: u32,
    bw: BitWriter,
}

impl RangeEncoder {
    pub fn new() -> Self {
        Self { low: 0, high: TOP, pending: 0, bw: BitWriter::new() }
    }

    pub fn encode_symbol(&mut self, low_count: u32, high_count: u32, total: u32) {
        let range = (self.high as u64).wrapping_sub(self.low as u64).wrapping_add(1);
        let new_high = self.low as u64 + (range * high_count as u64) / total as u64 - 1;
        let new_low = self.low as u64 + (range * low_count as u64) / total as u64;
        self.low = new_low as u32;
        self.high = new_high as u32;

        loop {
            if (self.high & ONE_HALF) == (self.low & ONE_HALF) {
                let bit = (self.high & ONE_HALF) >> 31;
                self.output_bit(bit as u8);
                self.low = (self.low << 1) & TOP;
                self.high = ((self.high << 1) | 1) & TOP;
            } else if self.low & ONE_FOURTH != 0 && self.high & ONE_FOURTH == 0 {
                self.pending += 1;
                self.low = (self.low << 1) & (TOP >> 1);
                self.high = ((self.high << 1) | ONE_HALF | 1) & TOP;
            } else {
                break;
            }
        }
    }

    fn output_bit(&mut self, bit: u8) {
        self.bw.put_bit(bit);
        while self.pending > 0 {
            self.bw.put_bit(bit ^ 1);
            self.pending -= 1;
        }
    }

    pub fn finish(mut self) -> Vec<u8> {
        self.pending += 1;
        let bit = (self.low & ONE_FOURTH) >> 30; // choose a middle bit
        self.output_bit(bit as u8);
        self.bw.flush()
    }
}

pub struct RangeDecoder<'a> {
    low: u32,
    high: u32,
    code: u32,
    br: BitReader<'a>,
}

impl<'a> RangeDecoder<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        let mut br = BitReader::new(data);
        let mut code = 0u32;
        for _ in 0..32 { code = (code << 1) | br.get_bit() as u32; }
        Self { low: 0, high: TOP, code, br }
    }

    pub fn decode_symbol(&mut self, cdf: &[(u32, u32)], total: u32) -> u8 {
        let range = (self.high as u64).wrapping_sub(self.low as u64).wrapping_add(1);
        let scaled_value = (((self.code as u64).wrapping_sub(self.low as u64) + 1) * total as u64 - 1) / range;

        // binary search over cdf to find symbol where scaled_value is in [low, high)
        let mut lo = 0usize;
        let mut hi = cdf.len();
        while lo < hi {
            let mid = (lo + hi) / 2;
            let (sym_low, sym_high) = cdf[mid];
            if scaled_value < sym_low as u64 {
                hi = mid;
            } else if scaled_value >= sym_high as u64 {
                lo = mid + 1;
            } else {
                // found: scaled_value is in [sym_low, sym_high)
                let sym = mid as u8;
                let new_high = self.low as u64 + (range * sym_high as u64) / total as u64 - 1;
                let new_low = self.low as u64 + (range * sym_low as u64) / total as u64;
                self.low = new_low as u32;
                self.high = new_high as u32;

                loop {
                    if (self.high & ONE_HALF) == (self.low & ONE_HALF) {
                        // shift
                        self.low = (self.low << 1) & TOP;
                        self.high = ((self.high << 1) | 1) & TOP;
                        self.code = ((self.code << 1) | self.br.get_bit() as u32) & TOP;
                    } else if self.low & ONE_FOURTH != 0 && self.high & ONE_FOURTH == 0 {
                        self.low = (self.low << 1) & (TOP >> 1);
                        self.high = ((self.high << 1) | ONE_HALF | 1) & TOP;
                        let bit = self.br.get_bit();
                        self.code = (((self.code ^ ONE_FOURTH) << 1) | bit as u32) & TOP;
                    } else {
                        break;
                    }
                }
                return sym;
            }
        }
        // fallback (shouldn't happen with valid CDF)
        if cdf.is_empty() { return 0; }
        let (sym_low, sym_high) = cdf[0];
        let new_high = self.low as u64 + (range * sym_high as u64) / total as u64 - 1;
        let new_low = self.low as u64 + (range * sym_low as u64) / total as u64;
        self.low = new_low as u32;
        self.high = new_high as u32;

        loop {
            if (self.high & ONE_HALF) == (self.low & ONE_HALF) {
                // shift
                self.low = (self.low << 1) & TOP;
                self.high = ((self.high << 1) | 1) & TOP;
                self.code = ((self.code << 1) | self.br.get_bit() as u32) & TOP;
            } else if self.low & ONE_FOURTH != 0 && self.high & ONE_FOURTH == 0 {
                self.low = (self.low << 1) & (TOP >> 1);
                self.high = ((self.high << 1) | ONE_HALF | 1) & TOP;
                let bit = self.br.get_bit();
                self.code = (((self.code ^ ONE_FOURTH) << 1) | bit as u32) & TOP;
            } else {
                break;
            }
        }

        0u8
    }
}

pub fn encode_bytes(input: &[u8], freqs: &[u32]) -> Result<Vec<u8>> {
    let (cdf, total) = build_cdf(freqs, 1 << 24);
    let mut enc = RangeEncoder::new();
    for &b in input {
        let (lo, hi) = cdf[b as usize];
        enc.encode_symbol(lo, hi, total);
    }
    Ok(enc.finish())
}

pub fn decode_bytes(encoded: &[u8], len: usize, freqs: &[u32]) -> Result<Vec<u8>> {
    let (cdf, total) = build_cdf(freqs, 1 << 24);
    let mut dec = RangeDecoder::new(encoded);
    let mut out = Vec::with_capacity(len);
    for _ in 0..len {
        let sym = dec.decode_symbol(&cdf, total);
        out.push(sym);
    }
    Ok(out)
}
