import argparse
import csv
import os
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path


def sizeof(path: Path) -> int:
    return path.stat().st_size


def run_cmd(cmd, input_path=None, output_path=None):
    start = time.perf_counter()
    subprocess.run(cmd, check=True)
    end = time.perf_counter()
    return end - start


def bench_file(ppc_bin: Path, zstd_bin: str, file_path: Path, tmpdir: Path):
    src_size = sizeof(file_path)

    # ppc compress/decompress
    ppc_out = tmpdir / (file_path.name + ".ppc")
    ppc_dec = tmpdir / (file_path.name + ".ppc.dec")

    t_enc = run_cmd([str(ppc_bin), "c", str(file_path), str(ppc_out)])
    t_dec = run_cmd([str(ppc_bin), "d", str(ppc_out), str(ppc_dec)])

    comp_size = sizeof(ppc_out)
    dec_size = sizeof(ppc_dec)
    assert dec_size == src_size, f"roundtrip mismatch for {file_path}"

    ratio = comp_size / src_size if src_size else 1.0
    enc_mb_s = (src_size / (1024 * 1024)) / t_enc if t_enc > 0 else 0.0
    dec_mb_s = (src_size / (1024 * 1024)) / t_dec if t_dec > 0 else 0.0

    # zstd baseline (level 3)
    zstd_out = tmpdir / (file_path.name + ".zst")
    zstd_dec = tmpdir / (file_path.name + ".zst.dec")

    t_zenc = run_cmd([zstd_bin, "-3", "-q", "-f", str(file_path), "-o", str(zstd_out)])
    t_zdec = run_cmd([zstd_bin, "-d", "-q", "-f", str(zstd_out), "-o", str(zstd_dec)])

    z_comp_size = sizeof(zstd_out)
    z_ratio = z_comp_size / src_size if src_size else 1.0
    z_enc_mb_s = (src_size / (1024 * 1024)) / t_zenc if t_zenc > 0 else 0.0
    z_dec_mb_s = (src_size / (1024 * 1024)) / t_zdec if t_zdec > 0 else 0.0

    weissman = (z_ratio / ratio) * (enc_mb_s / z_enc_mb_s) if z_enc_mb_s > 0 and ratio > 0 else 0.0

    return {
        "file": str(file_path),
        "size": src_size,
        "ppc_ratio": ratio,
        "ppc_enc_mb_s": enc_mb_s,
        "ppc_dec_mb_s": dec_mb_s,
        "zstd_ratio": z_ratio,
        "zstd_enc_mb_s": z_enc_mb_s,
        "zstd_dec_mb_s": z_dec_mb_s,
        "weissman_like": weissman,
    }


def main():
    parser = argparse.ArgumentParser(description="PPC benchmark runner")
    parser.add_argument("inputs", nargs="+", help="Files or directories to benchmark")
    parser.add_argument("--ppc-bin", default=str(Path(__file__).resolve().parents[1] / "rust-core" / "target" / "release" / "ppc"))
    parser.add_argument("--zstd-bin", default=shutil.which("zstd") or "zstd")
    parser.add_argument("--csv", default="bench_results.csv")
    args = parser.parse_args()

    ppc_bin = Path(args.ppc_bin)
    if not ppc_bin.exists():
        print(f"ppc binary not found at {ppc_bin}. Build it first (cargo build --release).", file=sys.stderr)
        sys.exit(1)

    files = []
    for inp in args.inputs:
        p = Path(inp)
        if p.is_dir():
            for root, _, names in os.walk(p):
                for n in names:
                    files.append(Path(root) / n)
        elif p.is_file():
            files.append(p)

    rows = []
    with tempfile.TemporaryDirectory() as td:
        tdp = Path(td)
        for f in files:
            try:
                res = bench_file(ppc_bin, args.zstd_bin, f, tdp)
                rows.append(res)
                print(f"OK: {f} ratio={res['ppc_ratio']:.3f} enc={res['ppc_enc_mb_s']:.1f}MB/s weiss={res['weissman_like']:.3f}")
            except Exception as e:
                print(f"FAIL: {f} {e}")

    with open(args.csv, "w", newline="") as fp:
        writer = csv.DictWriter(fp, fieldnames=list(rows[0].keys()) if rows else ["file"]) )
        writer.writeheader()
        writer.writerows(rows)


if __name__ == "__main__":
    main()
