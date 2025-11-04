#!/usr/bin/env python3
"""
Scoreboard for PPC benchmark results.
Displays Weissman-like scores and performance comparisons.
"""

import argparse
import csv
from pathlib import Path
from typing import List, Dict


def load_results(csv_path: Path) -> List[Dict]:
    """Load benchmark results from CSV."""
    results = []
    with open(csv_path, "r") as f:
        reader = csv.DictReader(f)
        for row in reader:
            results.append(row)
    return results


def format_size(bytes: int) -> str:
    """Format bytes as human-readable size."""
    for unit in ["B", "KB", "MB", "GB"]:
        if bytes < 1024.0:
            return f"{bytes:.1f} {unit}"
        bytes /= 1024.0
    return f"{bytes:.1f} TB"


def format_ratio(ratio: float) -> str:
    """Format compression ratio."""
    return f"{ratio * 100:.2f}%"


def print_scoreboard(results: List[Dict]):
    """Print formatted scoreboard."""
    if not results:
        print("No results to display.")
        return
    
    print("\n" + "=" * 100)
    print("PPC Compression Scoreboard")
    print("=" * 100)
    print()
    
    # Summary statistics
    weissman_scores = [float(r.get("weissman_like", 0)) for r in results if r.get("weissman_like")]
    ppc_ratios = [float(r.get("ppc_ratio", 1.0)) for r in results]
    zstd_ratios = [float(r.get("zstd_ratio", 1.0)) for r in results]
    ppc_enc_speeds = [float(r.get("ppc_enc_mb_s", 0)) for r in results if r.get("ppc_enc_mb_s")]
    ppc_dec_speeds = [float(r.get("ppc_dec_mb_s", 0)) for r in results if r.get("ppc_dec_mb_s")]
    
    print("Summary Statistics:")
    print(f"  Files tested: {len(results)}")
    if weissman_scores:
        avg_weiss = sum(weissman_scores) / len(weissman_scores)
        print(f"  Average Weissman-like score: {avg_weiss:.3f}")
        print(f"  Best Weissman score: {max(weissman_scores):.3f}")
    if ppc_ratios:
        avg_ppc = sum(ppc_ratios) / len(ppc_ratios)
        avg_zstd = sum(zstd_ratios) / len(zstd_ratios)
        print(f"  Average PPC ratio: {format_ratio(avg_ppc)}")
        print(f"  Average Zstd ratio: {format_ratio(avg_zstd)}")
        if avg_ppc < avg_zstd:
            improvement = ((avg_zstd - avg_ppc) / avg_zstd) * 100
            print(f"  PPC improvement: {improvement:.1f}% better compression")
    if ppc_enc_speeds:
        avg_enc = sum(ppc_enc_speeds) / len(ppc_enc_speeds)
        print(f"  Average encode speed: {avg_enc:.1f} MB/s")
    if ppc_dec_speeds:
        avg_dec = sum(ppc_dec_speeds) / len(ppc_dec_speeds)
        print(f"  Average decode speed: {avg_dec:.1f} MB/s")
    print()
    
    # Detailed table
    print("Detailed Results:")
    print("-" * 100)
    print(f"{'File':<40} {'Size':<10} {'PPC':<10} {'Zstd':<10} {'Weiss':<8} {'Enc MB/s':<10} {'Dec MB/s':<10}")
    print("-" * 100)
    
    for r in results:
        file_path = Path(r.get("file", ""))
        file_name = file_path.name[:38] if file_path else r.get("file", "")[:38]
        size = int(r.get("size", 0))
        ppc_ratio = float(r.get("ppc_ratio", 1.0))
        zstd_ratio = float(r.get("zstd_ratio", 1.0))
        weiss = float(r.get("weissman_like", 0))
        enc_speed = float(r.get("ppc_enc_mb_s", 0))
        dec_speed = float(r.get("ppc_dec_mb_s", 0))
        
        print(f"{file_name:<40} {format_size(size):<10} {format_ratio(ppc_ratio):<10} "
              f"{format_ratio(zstd_ratio):<10} {weiss:>7.3f} {enc_speed:>9.1f} {dec_speed:>9.1f}")
    
    print("-" * 100)
    print()
    
    # Win/loss analysis
    wins = sum(1 for r in results if float(r.get("ppc_ratio", 1.0)) < float(r.get("zstd_ratio", 1.0)))
    losses = len(results) - wins
    print(f"Compression comparison: {wins} wins, {losses} losses vs Zstd")
    print()


def main():
    parser = argparse.ArgumentParser(description="Display PPC benchmark scoreboard")
    parser.add_argument("csv", type=Path, help="CSV file with benchmark results")
    parser.add_argument("--sort", choices=["weissman", "ratio", "size"], default="weissman",
                       help="Sort by field (default: weissman)")
    args = parser.parse_args()
    
    if not args.csv.exists():
        print(f"Error: CSV file not found: {args.csv}", file=sys.stderr)
        return 1
    
    results = load_results(args.csv)
    
    # Sort results
    if args.sort == "weissman":
        results.sort(key=lambda r: float(r.get("weissman_like", 0)), reverse=True)
    elif args.sort == "ratio":
        results.sort(key=lambda r: float(r.get("ppc_ratio", 1.0)))
    elif args.sort == "size":
        results.sort(key=lambda r: int(r.get("size", 0)), reverse=True)
    
    print_scoreboard(results)
    return 0


if __name__ == "__main__":
    import sys
    sys.exit(main())
