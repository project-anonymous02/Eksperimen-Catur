# Rust Search Engine

This directory contains an experimental Rust UCI chess engine, separate from the Stockfish.js 19 Lite baseline.

## Important distinction

This is not a source-to-source conversion or an official Rust port of Stockfish 19. Stockfish's search, NNUE evaluator, and engine core are C++. Rewriting that complete codebase faithfully in Rust is a major engineering and validation project; changing the language alone does not guarantee faster search or stronger moves.

This is an independent implementation for experimenting with search algorithms. It does not reuse Stockfish's NNUE network and should not be represented as equally strong as Stockfish.

## Search features

- Iterative deepening with aspiration windows.
- Negamax alpha-beta search and principal-variation search (PVS).
- Late-move reductions for late quiet moves.
- Quiescence search to reduce horizon effects.
- Transposition table with Zobrist position keys and bound types.
- Move ordering: transposition-table move, promotions, MVV-LVA captures, and killer moves.
- Time-managed search and asynchronous UCI stop handling.
- Legal move generation and board-state handling through the Rust chess crate.

## Build and run

Requires stable Rust. Use a release build for meaningful performance:

    cargo build --release
    ./target/release/eksperimen-catur-rust

Example UCI session:

    uci
    isready
    position startpos moves e2e4 e7e5
    go depth 8

## Tests

    cargo fmt --all -- --check
    cargo test --release
    cargo clippy --all-targets -- -D warnings

The perft regression test checks standard initial-position counts through depth 3 (20, 400, 8,902). GitHub Actions formats the source, then runs optimized tests and Clippy.

## Performance notes

Compare engines on the same device, positions, and time limits. Record depth, nodes, elapsed time, and playing strength over a test suite; nodes per second alone does not measure move quality. This experimental engine is not a drop-in replacement for Stockfish's strength.

The Stockfish.js 19 Lite files remain in the sibling engine directory as the reference baseline.
