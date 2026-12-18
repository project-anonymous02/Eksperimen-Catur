# Eksperimen-Catur

Porting project for **Stockfish 19 Lite single-threaded** from Stockfish.js/C++ to Rust.

## Engines

- `engine/stockfish-19-lite-single.js` + `.wasm`: pinned Stockfish.js 19.0.1 Lite reference build.
- `rust-engine/`: Rust reimplementation in progress. It is not yet feature- or strength-equivalent to the reference.
- `rust-engine/networks/nn-61e7af4bb97d.nnue`: exact Lite NNUE network referenced by the original wrapper, preserved for the Rust evaluator port.

See [`rust-engine/PORTING_STATUS.md`](rust-engine/PORTING_STATUS.md) for pinned commits, checksums, remaining modules, and validation requirements.

## Website: Engine Chess

A responsive browser UI for playing against the Rust UCI engine or running Rust-vs-Rust matches. It includes configurable time controls, adaptive clock-based search budgets, FEN/PGN tools, board themes, move history, and engine telemetry.

Run instructions and the current integration limitations are documented in [website/README.md](website/README.md). The web bridge launches the native Rust binary locally; it does not silently substitute the separate Stockfish.js/WASM reference engine.

## Upstream

- https://github.com/nmrugg/stockfish.js/tree/v19.0.1
- https://github.com/official-stockfish/Stockfish/tree/sf_19

## License

Stockfish and Stockfish.js are GPL-3.0. The corresponding license is included at `LICENSES/Stockfish-COPYING.txt`. Network attribution is recorded in `rust-engine/networks/README.md`.

## Vercel deployment

Engine Chess is configured for Vercel from the repository root. Its build compiles the Rust engine for the Vercel Linux runtime, publishes the browser UI, and bundles the binary into the WebSocket Function at /api/engine. See website/README.md for the runtime limits and local instructions.

The hosted Engine Chess UI sends commands to a Vercel Function. The Rust chess engine is compiled for and executed inside the Vercel runtime, not in the visitor's browser. Its UCI Threads option performs parallel root search and is capped to the CPU resources available to the function.
