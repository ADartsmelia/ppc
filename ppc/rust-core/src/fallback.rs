use std::io::{Read, Write};

use anyhow::{Context, Result};

use crate::CodecOptions;

pub fn compress_zstd_passthrough<R: Read, W: Write>(input: &mut R, output: &mut W, _options: &CodecOptions) -> Result<()> {
    // Temporary pass-through using zstd streaming API
    let mut enc = zstd::stream::Encoder::new(output, 3).context("failed to init zstd encoder")?;
    std::io::copy(input, &mut enc).context("zstd encode copy failed")?;
    enc.finish().context("zstd finish failed")?;
    Ok(())
}

pub fn decompress_zstd_passthrough<R: Read, W: Write>(input: &mut R, output: &mut W) -> Result<()> {
    let mut dec = zstd::stream::Decoder::new(input).context("failed to init zstd decoder")?;
    std::io::copy(&mut dec, output).context("zstd decode copy failed")?;
    Ok(())
}
