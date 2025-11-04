# Node wrapper (N-API)

This package will expose the `ppc` compressor/decompressor to Node.js via N-API.

Planned exports:

- `compress(input: Buffer | Uint8Array): Promise<Buffer>`
- `decompress(input: Buffer | Uint8Array): Promise<Buffer>`

Build tooling TBD (napi-rs or node-addon-api).
