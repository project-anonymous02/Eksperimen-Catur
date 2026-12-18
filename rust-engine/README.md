# Stockfish 19 Lite - Rust Version

**Status: active port, not yet feature- or strength-equivalent.** This crate is the Rust reimplementation track for Stockfish.js 19.0.1 Lite, single-threaded. The pinned C++/WASM build remains available as the reference engine.

See [PORTING_STATUS.md](PORTING_STATUS.md) for exact source revisions, the small NNUE asset, implementation status, and parity requirements.

## Build

Requires stable Rust:

    cargo build --release
    cargo run --release

The UCI executable and search now run on the in-repository native Rust `stockfish::Position` and `Move` implementation; the transitional `chess` crate dependency has been removed. The evaluator is still simplified, and Stockfish Lite NNUE inference and search parity are not complete.

## Tests

    cargo fmt --all
    cargo test --release
    cargo clippy --all-targets -- -D warnings

The integration suite also launches the real UCI executable and validates its handshake and returned legal move.

## Reference network

`networks/nn-61e7af4bb97d.nnue` is the exact 1,166,381-byte Lite network named in the Stockfish.js wrapper. Its SHA-256 is recorded in `networks/SHA256SUMS`. It is preserved for the NNUE loader port; the current Rust executable does not yet load or evaluate it.
