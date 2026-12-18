# Stockfish 19 Lite - Rust Version

**Development port / work in progress.** This crate is the Rust reimplementation track for the Stockfish.js 19 Lite single-threaded engine. It is not yet feature- or strength-equivalent to the upstream engine.

See [PORTING_STATUS.md](PORTING_STATUS.md) for exact upstream pins, completed Rust components, missing subsystems, validation requirements, and the porting roadmap.

## Build and run

Requires stable Rust. Build optimized code for performance measurements:

    cargo build --release
    ./target/release/stockfish-19-lite-rust

Example UCI session:

    uci
    isready
    position startpos moves e2e4 e7e5
    go depth 8

## Tests

    cargo fmt --all
    cargo test --release
    cargo clippy --all-targets -- -D warnings

The current engine is an early Rust implementation with a simplified evaluator. The pinned Stockfish.js Lite build remains the reference oracle until the Rust position, NNUE, and search subsystems achieve parity.
