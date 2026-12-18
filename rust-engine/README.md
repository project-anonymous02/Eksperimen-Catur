# Stockfish 19 Lite - Rust Version

**Status: active port, not yet feature- or strength-equivalent.** This crate is the Rust reimplementation track for Stockfish.js 19.0.1 Lite, single-threaded. The pinned C++/WASM build remains available as the reference engine.

See [PORTING_STATUS.md](PORTING_STATUS.md) for exact source revisions, the small NNUE asset, implementation status, and parity requirements.

## Build

Requires stable Rust:

    cargo build --release
    cargo run --release

The current UCI executable still uses the transitional `chess` crate search path. The native `stockfish::Position` module is a separate Rust rules-core under active integration and validation; do not interpret this build as a completed Stockfish port.

## Tests

    cargo fmt --all
    cargo test --release
    cargo clippy --all-targets -- -D warnings

## Reference network

`networks/nn-61e7af4bb97d.nnue` is the exact 1,166,381-byte Lite network named in the Stockfish.js wrapper. Its SHA-256 is recorded in `networks/SHA256SUMS`. It is preserved for the NNUE loader port; the current Rust executable does not yet load or evaluate it.
