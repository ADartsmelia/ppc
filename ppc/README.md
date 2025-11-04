# PPC (Pied-Piper-Compatible)

**Hybrid lossless compressor with optional perceptual (lossy) add-on for media.**

## Quick Start

```bash
# Build
cd rust-core
cargo build --release

# Compress
./target/release/ppc c input.txt output.ppc

# Decompress
./target/release/ppc d output.ppc output.txt

# Streaming
echo "Hello PPC" | ./target/release/ppc c - - | ./target/release/ppc d - -
```

## Video/Audio Evaluation

**Evaluate middle-out streaming on your video files:**

```bash
cd rust-core
cargo build --release --example evaluate_video
./target/release/examples/evaluate_video your_video.mp4
```

This will:
- Analyze video/audio file structure
- Compare static codec vs middle-out compression
- Show streaming metrics (latency, progressive enhancement)
- Identify pivot regions (automatic keyframe detection)
- Display detailed performance comparisons

## Features

✅ **Lossless Compression** - Perfect roundtrip reconstruction  
✅ **Middle-Out Algorithm** - Bi-directional context modeling  
✅ **Content-Defined Chunking** - Stable boundaries for deduplication  
✅ **Multiple Codecs** - Static, middle-out, neural (placeholder)  
✅ **Live Streaming** - Pivot-based adaptive streaming  
✅ **Video Evaluation** - Test on actual video/audio files  
✅ **Format Versioning** - Backward compatible headers  

## Architecture

- **Preprocess & Chunk**: Rabin-Karp content-defined chunking
- **Modeling**: Middle-out traversal with bi-directional context
- **Entropy Coding**: Range coder with Zstd fallback
- **Neural Predictor**: Byte-level Transformer (Week 3 - infrastructure ready)

## Project Structure

```
ppc/
├── rust-core/      # Core compressor (Rust)
├── python/         # Training scripts, model definition
├── bench/          # Benchmark harness and scoreboard
├── models/         # Trained ONNX models (placeholder)
├── node/           # Node.js wrapper (planned)
└── docs/           # Documentation
```

## Benchmarks

```bash
# Generate test data
python bench/generate_test_data.py --out-dir test_data

# Run benchmarks
python bench/run.py test_data --csv results.csv

# View scoreboard
python bench/scoreboard.py results.csv
```

## Evaluation Tools

### 1. General Streaming Evaluation
```bash
cargo run --release --example evaluate_streaming
```
Compares codecs on various data types.

### 2. Video/Audio Evaluation
```bash
cargo run --release --example evaluate_video your_video.mp4
```
Evaluates middle-out streaming on actual video/audio files.

### 3. Live Streaming Demo
```bash
cargo run --release --example live_streaming
```
Demonstrates progressive streaming with priority levels.

## Documentation

- [ROADMAP.md](docs/ROADMAP.md) - Full development plan
- [MVP_STATUS.md](docs/MVP_STATUS.md) - Current completion status
- [LIVE_STREAMING.md](docs/LIVE_STREAMING.md) - Streaming features
- [VIDEO_EVALUATION.md](docs/VIDEO_EVALUATION.md) - Video evaluation guide
- [STREAMING_EVALUATION.md](docs/STREAMING_EVALUATION.md) - Evaluation methodology
- [EVALUATION_RESULTS.md](docs/EVALUATION_RESULTS.md) - Results summary
- [INNOVATIVE_USES.md](docs/INNOVATIVE_USES.md) - Creative applications

## MVP Status

**~90% Complete** - Core functionality is working and tested.

✅ Working:
- Lossless compression/decompression
- Middle-out bi-directional compression
- Content-defined chunking
- Range coding
- CLI tool
- Benchmark harness
- Streaming prototype
- Video evaluation tool

⚠️ Pending:
- ONNX Runtime integration (infrastructure ready)
- Neural model training
- Real dataset validation

## License

TBD

## Contributing

See [ROADMAP.md](docs/ROADMAP.md) for development plan and milestones.
