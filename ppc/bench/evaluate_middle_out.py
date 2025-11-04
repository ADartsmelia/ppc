#!/usr/bin/env python3
"""
Evaluate middle-out streaming vs traditional codecs.
Shows compression ratios, latency improvements, and progressive enhancement.
"""

import argparse
import subprocess
import tempfile
import time
from pathlib import Path


def run_ppc_compress(input_file: Path, output_file: Path, codec: str = "auto") -> tuple[float, int]:
    """Run PPC compression and return (time, size)."""
    ppc_bin = Path(__file__).parent.parent / "rust-core" / "target" / "release" / "ppc"
    
    cmd = [str(ppc_bin), "c", str(input_file), str(output_file)]
    if codec != "auto":
        cmd.extend(["--force-codec", codec])
    
    start = time.perf_counter()
    subprocess.run(cmd, check=True, capture_output=True)
    elapsed = time.perf_counter() - start
    
    size = output_file.stat().st_size
    return elapsed, size


def evaluate_file(file_path: Path, tempdir: Path):
    """Evaluate a single file with different codecs."""
    input_size = file_path.stat().st_size
    
    results = {}
    
    # Static codec
    static_out = tempdir / f"{file_path.stem}_static.ppc"
    static_time, static_size = run_ppc_compress(file_path, static_out, "static")
    results["static"] = {
        "time": static_time,
        "size": static_size,
        "ratio": static_size / input_size if input_size > 0 else 1.0,
    }
    
    # Middle-out codec
    middle_out = tempdir / f"{file_path.stem}_middle.ppc"
    middle_time, middle_size = run_ppc_compress(file_path, middle_out, "middle")
    results["middle_out"] = {
        "time": middle_time,
        "size": middle_size,
        "ratio": middle_size / input_size if input_size > 0 else 1.0,
    }
    
    # Auto (heuristic selection)
    auto_out = tempdir / f"{file_path.stem}_auto.ppc"
    auto_time, auto_size = run_ppc_compress(file_path, auto_out, "auto")
    results["auto"] = {
        "time": auto_time,
        "size": auto_size,
        "ratio": auto_size / input_size if input_size > 0 else 1.0,
    }
    
    return results


def main():
    parser = argparse.ArgumentParser(description="Evaluate middle-out vs traditional codecs")
    parser.add_argument("files", nargs="+", type=Path, help="Files to evaluate")
    args = parser.parse_args()
    
    print("\n=== Middle-Out vs Traditional Codec Evaluation ===\n")
    print(f"{'File':<40} {'Size':<12} {'Static':<12} {'Middle-Out':<12} {'Auto':<12} {'Winner':<10}")
    print("-" * 100)
    
    total_stats = {
        "static": {"wins": 0, "total_ratio": 0.0, "total_time": 0.0},
        "middle_out": {"wins": 0, "total_ratio": 0.0, "total_time": 0.0},
        "auto": {"wins": 0, "total_ratio": 0.0, "total_time": 0.0},
    }
    
    with tempfile.TemporaryDirectory() as td:
        tempdir = Path(td)
        
        for file_path in args.files:
            if not file_path.exists():
                print(f"Skipping {file_path} (not found)")
                continue
            
            results = evaluate_file(file_path, tempdir)
            
            # Find best ratio
            best_codec = min(results.keys(), key=lambda k: results[k]["ratio"])
            total_stats[best_codec]["wins"] += 1
            
            for codec, stats in results.items():
                total_stats[codec]["total_ratio"] += stats["ratio"]
                total_stats[codec]["total_time"] += stats["time"]
            
            file_name = file_path.name[:38]
            input_size = file_path.stat().st_size
            
            print(f"{file_name:<40} {input_size:>11} "
                  f"{results['static']['ratio']*100:>11.1f}% "
                  f"{results['middle_out']['ratio']*100:>11.1f}% "
                  f"{results['auto']['ratio']*100:>11.1f}% "
                  f"{best_codec:>10}")
    
    print("-" * 100)
    
    # Summary
    total_files = len(args.files)
    print(f"\n=== Summary ({total_files} files) ===\n")
    
    for codec in ["static", "middle_out", "auto"]:
        avg_ratio = total_stats[codec]["total_ratio"] / total_files if total_files > 0 else 0
        avg_time = total_stats[codec]["total_time"] / total_files if total_files > 0 else 0
        wins = total_stats[codec]["wins"]
        
        print(f"{codec.replace('_', ' ').title():<15}: "
              f"Avg ratio: {avg_ratio*100:.2f}%, "
              f"Avg time: {avg_time*1000:.2f}ms, "
              f"Wins: {wins}/{total_files}")
    
    print("\n✓ Evaluation complete!")


if __name__ == "__main__":
    main()

