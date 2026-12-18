# Eksperimen-Catur

Porting project for **Stockfish 19 Lite single-threaded** from Stockfish.js/C++ to Rust.

## Engines

- `engine/stockfish-19-lite-single.js` + `.wasm`: pinned Stockfish.js 19.0.1 Lite reference build.
- `rust-engine/`: Rust reimplementation in progress. It is not yet feature- or strength-equivalent to the reference.
- `rust-engine/networks/nn-61e7af4bb97d.nnue`: exact Lite NNUE network referenced by the original wrapper, preserved for the Rust evaluator port.

See [`rust-engine/PORTING_STATUS.md`](rust-engine/PORTING_STATUS.md) for pinned commits, checksums, remaining modules, and validation requirements.

## Upstream

- https://github.com/nmrugg/stockfish.js/tree/v19.0.1
- https://github.com/official-stockfish/Stockfish/tree/sf_19

## License

Stockfish and Stockfish.js are GPL-3.0. The corresponding license is included at `LICENSES/Stockfish-COPYING.txt`. Network attribution is recorded in `rust-engine/networks/README.md`.
