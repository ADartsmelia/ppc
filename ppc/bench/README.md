# Benchmarks

Datasets:
- Calgary/Canterbury
- Silesia
- Real-world files (add symlinks or instructions)

Metrics:
- Compression ratio
- Encode/Decode MB/s
- Weissman-like score = (baseline_ratio / our_ratio) × (our_speed / baseline_speed)

Runner usage:
```
python bench/run.py <files_or_dirs> --ppc-bin ppc/rust-core/target/release/ppc --csv results.csv
```

CSV columns:
- `file`, `size`, `ppc_ratio`, `ppc_enc_mb_s`, `ppc_dec_mb_s`, `zstd_ratio`, `zstd_enc_mb_s`, `zstd_dec_mb_s`, `weissman_like`
