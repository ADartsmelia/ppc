#!/usr/bin/env python3
"""
Generate test datasets for benchmarking PPC.
Creates synthetic data that mimics Calgary/Canterbury corpus patterns.
"""

import argparse
import random
from pathlib import Path


def generate_text_like(size: int) -> bytes:
    """Generate text-like data (high repetition, common words)."""
    words = [b"the", b"quick", b"brown", b"fox", b"jumps", b"over", b"lazy", b"dog",
             b"hello", b"world", b"test", b"data", b"compression", b"algorithm"]
    
    result = []
    while len(result) < size:
        word = random.choice(words)
        result.extend(word)
        if random.random() < 0.3:  # Add space/punctuation
            result.append(ord(' '))
        if random.random() < 0.05:  # Newline
            result.append(ord('\n'))
    
    return bytes(result[:size])


def generate_binary_like(size: int) -> bytes:
    """Generate binary-like data (structured, some repetition)."""
    result = []
    patterns = [bytes([i, i+1, i+2, i+3]) for i in range(0, 250, 4)]
    
    while len(result) < size:
        if random.random() < 0.7:
            # Repeat pattern
            pattern = random.choice(patterns)
            result.extend(pattern * random.randint(1, 10))
        else:
            # Random bytes
            result.append(random.randint(0, 255))
    
    return bytes(result[:size])


def generate_mixed(size: int) -> bytes:
    """Generate mixed data (text and binary sections)."""
    result = []
    section_size = size // 10
    
    for i in range(10):
        if i % 2 == 0:
            result.extend(generate_text_like(section_size))
        else:
            result.extend(generate_binary_like(section_size))
    
    return bytes(result[:size])


def generate_random(size: int) -> bytes:
    """Generate random data (high entropy)."""
    return bytes(random.randint(0, 255) for _ in range(size))


def main():
    parser = argparse.ArgumentParser(description="Generate test datasets")
    parser.add_argument("--out-dir", type=Path, default=Path("test_data"))
    parser.add_argument("--sizes", nargs="+", type=int, default=[1024, 10240, 102400, 1024000])
    args = parser.parse_args()
    
    args.out_dir.mkdir(exist_ok=True)
    
    generators = {
        "text": generate_text_like,
        "binary": generate_binary_like,
        "mixed": generate_mixed,
        "random": generate_random,
    }
    
    print("Generating test datasets...")
    for name, gen_fn in generators.items():
        for size in args.sizes:
            filename = args.out_dir / f"{name}_{size}.dat"
            data = gen_fn(size)
            filename.write_bytes(data)
            print(f"  Created {filename} ({len(data)} bytes)")
    
    print(f"\nTest data generated in {args.out_dir}/")
    print(f"Run benchmarks with:")
    print(f"  python bench/run.py {args.out_dir} --csv bench_results.csv")


if __name__ == "__main__":
    main()

