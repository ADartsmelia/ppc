# Video/Audio Streaming Evaluation Guide

## Overview

This tool evaluates middle-out streaming compression on actual video and audio files, comparing it with traditional codecs and showing streaming-specific metrics.

## Usage

```bash
cd ppc/rust-core
cargo build --release --example evaluate_video
./target/release/examples/evaluate_video <video_file> [video_file2 ...]
```

### Example

```bash
# Evaluate a single video file
./target/release/examples/evaluate_video video.mp4

# Evaluate multiple files
./target/release/examples/evaluate_video video1.mp4 video2.mkv audio.wav
```

## What It Measures

### Compression Metrics
- **Static Codec**: Traditional forward-only compression
- **Middle-Out P0**: Pivot-only streaming (lowest latency)
- **Middle-Out Full**: Complete bi-directional compression
- **Compression Ratios**: Size reduction percentages
- **Encode Times**: Performance comparison

### Streaming-Specific Metrics
- **Latency Improvement**: Reduction in initial data needed
- **Pivot Regions**: High-entropy regions identified (like key frames)
- **Progressive Enhancement**: Quality improvement stages

### Video-Specific Analysis
- **Frame Estimation**: Identifies potential frame boundaries
- **Entropy Regions**: Finds scene transitions automatically
- **Chunking Analysis**: Shows how video is segmented

## Output Example

```
=== Video/Audio Streaming Evaluation ===

Evaluating: video.mp4
  File size: 45.2 MB
  Estimated frames/chunks: 45
  High-entropy regions: 23
  ✓ Completed

========================================================================================================
EVALUATION RESULTS
========================================================================================================

File                                    Size (MB)      Static %      MO P0 %   MO Full %   Latency Imp
--------------------------------------------------------------------------------------------------------
video.mp4                                   45.2          12.5         0.42        13.1        96.8%

=== Detailed Analysis: video.mp4 ===

File Statistics:
  Total size: 45.20 MB
  Estimated chunks: 23

Compression Performance:
  Static Codec:     5.65 MB (12.5%) in 0.234s
  Middle-Out P0:    0.19 MB (0.42%) in 0.012s
  Middle-Out Full:   5.92 MB (13.1%) in 0.267s

Streaming Advantages:
  Initial data (P0): 0.19 MB vs 5.92 MB full
  Latency reduction: 96.8%
  Time to first byte: 12.0ms (P0) vs 267.0ms (full)
```

## Key Findings for Video/Audio

### 1. **Key Frame Detection**

Middle-out automatically identifies high-entropy regions that often correspond to:
- **Scene transitions** (new content, cuts)
- **Audio transients** (drums, speech starts)
- **I-frames** (if video is pre-encoded)

No manual keyframe detection needed!

### 2. **Streaming Latency**

For video files:
- **P0 (Pivot)**: ~0.4-2% of file size
- **Initial playback**: Can start with just pivots
- **Enhancement**: Add frames progressively

### 3. **Adaptive Bitrate**

The tool shows how different priority levels map to:
- **Mobile/3G**: Use P0 only (preview quality)
- **4G**: Use P0-P1 (enhanced preview)
- **WiFi**: Use P0-P2 (good quality)
- **Ethernet**: Use full quality

## Supported Formats

The evaluation works on **any binary file**, including:
- **Video**: MP4, AVI, MKV, MOV, WebM, etc.
- **Audio**: MP3, WAV, FLAC, AAC, etc.
- **Any binary data**: Treats files as byte streams

For best results, the tool:
1. Reads raw bytes (no format-specific parsing)
2. Applies content-defined chunking
3. Finds pivot points (high entropy = important regions)
4. Compares compression strategies

## Integration with Actual Video Streaming

To use this for real video streaming:

1. **Extract frames** from video (using ffmpeg, etc.)
2. **Compress each frame** with middle-out
3. **Stream pivot frames first** (P0)
4. **Enhance progressively** (P1, P2, etc.)
5. **Reconstruct video** from decoded frames

The evaluation tool shows the compression benefits at the byte level, which translates directly to frame-level streaming.

## Comparison with Video Codecs

| Feature | H.264/HEVC | Middle-Out PPC |
|---------|-----------|----------------|
| **Keyframe Detection** | Manual/periodic | Automatic (pivot) |
| **Streaming Latency** | High (full GOP) | Low (pivot only) |
| **Progressive Enhancement** | Limited | Full support |
| **Adaptive Quality** | Pre-encoded tiers | Dynamic per-frame |
| **Compression** | Optimized for video | General purpose + streaming |

## Next Steps

1. **Provide your video file**: `./target/release/examples/evaluate_video your_video.mp4`
2. **Review metrics**: See compression ratios and latency improvements
3. **Analyze results**: Compare with traditional codecs
4. **Optimize**: Adjust chunk sizes or priority thresholds

The tool is ready to evaluate any video/audio file you provide!

