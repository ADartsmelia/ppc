# PPC Roadmap (MVP: 2–4 weeks)

## Goals
- Hybrid lossless compressor with optional perceptual (lossy) add-on for media.
- Competitive with Zstd level 3–5 on ratio/speed; better on mixed/text.
- Practical decode latency target: < 2× Zstd decode.

## Architecture
- Preprocess & Chunk
  - Content-defined chunking (Rabin-Karp rolling hash) for stable boundaries
  - Lightweight transforms: delta, BWT-like reorder (later), RLE when beneficial
- Modeling
  - Middle-out traversal with pivot chosen by local entropy
  - Bi-directional context: forward (left→right) and backward (right→left)
  - Merge predictions into symbol probabilities
  - Neural predictor (tiny byte-level Transformer) as optional upgrade
- Entropy Coding
  - Range coder/ANS implementation
  - Fallback: Zstandard when model gives no gain
- Lossy (Media) Path (Optional)
  - Autoencoder → quantized latents → entropy code
  - Off by default for archives/code

## File Format (draft)
- Container header (little-endian):
  - magic: `b"PPC\x01"`
  - flags: bitfield (lossless=1, lossy=2, has_neural=4, reserved)
  - model_version: u16 (neural/PPM config)
  - chunk_size_target: u32
  - reserved: u32
- Chunk records (repeat):
  - chunk_len: u32
  - pivot_index: u32 (for deterministic decode)
  - codec_tag: u8 (0=range,1=ans,2=zstd,3=lossy)
  - aux_len: u16 (e.g., neural state id/seed)
  - aux_bytes[aux_len]
  - payload[chunk_len]
- Footer: optional checksum/table-of-contents

Decoding is deterministic from pivot + traversal order + model version.

## Middle-out (concrete)
- For chunk C[0..N): select pivot `p = argmax local_entropy(C, window=w)`
- Emit symbol at p, then pairs (p-1, p+1), (p-2, p+2), …
- At step k, condition on already decoded left/right contexts
- Merge forward/backward distributions, convert to CDF, feed range/ANS

## Week-by-Week Plan

### Week 1 — Baseline & Plumbing
- CLI and IO
  - `ppc c|d` with stdin/stdout support
  - Simple header writer/reader; Zstd passthrough for now
- Chunking
  - Rabin-Karp content-defined chunker with min/avg/max constraints
  - Configurable target chunk size (e.g., 128–512 KiB)
- Transforms
  - Delta coding for numeric-like spans (heuristic gate)
  - RLE where beneficial (short/long run thresholds)
- Entropy Coding
  - Range coder or rANS (u32) core with API
- Harness
  - Dataset runner for Calgary/Canterbury, Silesia
  - Metrics: ratio, MB/s (encode/decode), memory approx

Deliverable: working lossless pipeline with range coder; Zstd fallback retained.

### Week 2 — Bi-dir Classical Model
- Models
  - Forward and backward n-gram/PPM (up to order-5/6) with escape handling
  - Low-memory contexts with hash tables; pruning/rescaling
- Middle-out
  - Pivot selection via windowed entropy
  - Deterministic traversal and probability queries per symbol
- Merge
  - Probability-space mean to start; optionally logit-avg later
- Benchmarks
  - Compare vs Zstd on datasets; store logs/CSVs

Deliverable: bi-dir middle-out pipeline beating/tying Zstd on text/mixed.

### Week 3 — Tiny Neural Predictor
- PyTorch
  - Byte-level Transformer, 2–4 layers, 256–512 hidden, GELU, dropout low
  - Train on mixed corpora; early-stop; eval cross-entropy
  - Export ONNX; optional dynamic axes; PTQ/quantization optional
- Integration (Rust)
  - ONNX Runtime inference wrapper
  - Rolling window state cache per chunk
- Policy
  - If neural cross-entropy gain over PPM > threshold, use neural; else PPM

Deliverable: neural-assisted mode that provides wins on some heterogeneous data.

### Week 4 — Polish & Weissman-like Score
- Metric
  - Weissman-like = (baseline_ratio / our_ratio) × (our_speed / baseline_speed)
- Tuning
  - Chunk size, pivot window, model orders, thresholds, transform gates
- Packaging
  - `ppc c file` / `ppc d file`
  - Streaming mode stable; tests (unit/integration/fuzz)
  - Node wrapper API stabilized; Python harness finished

Deliverable: polished MVP with scoreboard and docs.

## Implementation Notes
- Rabin-Karp chunking
  - Rolling hash parameters; min/max chunk size; normalization step
- PPM specifics
  - Escape method (e.g., PPMC-like); symbol exclusion; smoothing
  - Backward model over reversed chunk with aligned indices
- Merge strategies
  - Start with probability arithmetic mean; move to logit average if stable
- Entropy coder
  - Use cumulative counts; normalize to power-of-two when convenient; renorm policy
- Neural integration
  - Batch small windows when possible; quantized ONNX for speed; cache KV if using transformer decoder-style
- Determinism
  - Persist pivot index, model version, and traversal spec in header/chunk

## Evaluation & Success Criteria
- General data: Meet/beat Zstd 3–5 on subset; better on mixed/text
- Binaries: avoid regressions via fallback
- Latency: decode < 2× Zstd target
- Scoreboard script outputs ratio/speed and Weissman-like score

## Risks & Mitigations
- Neural overhead: gate on gain threshold; quantize; cache states; chunk-size floor
- Decoder complexity: store pivot index and deterministic ordering; small headers
- Model drift: versioned models; bake version into header; reproducible training
- Memory: cap model windows and PPM tables; streaming-friendly design

## Work Items (tracked as TODOs)
- Week 1: chunking, transforms, range coder, harness
- Week 2: PPM fwd/back, pivot/traversal, merge, benchmarks
- Week 3: Train/export ONNX, integrate ORT, heuristic
- Week 4: Weissman metric, tuning, packaging, tests
