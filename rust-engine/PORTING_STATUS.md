# Stockfish 19 Lite - Rust Version: port status

**Status: early development port, not feature- or strength-equivalent yet.**

This project targets a Rust reimplementation of the *Lite, single-threaded* Stockfish.js 19 engine. The name describes the target and project direction; it does not imply endorsement by or affiliation with the Stockfish developers.

## Exact upstream target

| Component | Pinned source |
|---|---|
| Stockfish.js release | `nmrugg/stockfish.js` tag `v19.0.1`, commit `0d5dd7944f88c817c07a26bc4fb1905d5f9c46d6` |
| Stockfish core | `official-stockfish/Stockfish` tag `sf_19`, commit `edb0d9db6731067ec50ce619ff372b463bc4dd5d` |
| Lite NNUE network | `nn-61e7af4bb97d.nnue`, credited in the upstream wrapper to Chris Bao (`sscg13`); SHA-256 `61e7af4bb97d51eeeb25d322916f86513b5cd3a827ce189c98c6e31946f99e5b` |
| Reference build | `engine/stockfish-19-lite-single.js` + `engine/stockfish-19-lite-single.wasm` |

The checked-in wrapper identifies the exact Lite network as `nn-61e7af4bb97d`. The Rust port must reproduce the Stockfish.js v19.0.1 build configuration and this network, not silently substitute the full 98 MB Stockfish network. The reference engine must remain available for differential tests until the Rust port reproduces its behavior.

## Current Rust implementation

### Implemented in Rust

- UCI process shell and asynchronous stop handling, now using the native Rust `Position`/`Move` core rather than the `chess` crate.
- Iterative deepening, negamax alpha-beta, PVS, aspiration windows, LMR and quiescence search operating on the native Position model.
- Hash-based transposition table and killer-move ordering.
- Foundational Rust types: `Color`, `Piece`, `Square`, compact 16-bit `Move`, and `Bitboard`.
- Rust attack generation for pawns, knights, kings, rooks, bishops, and queens, with blocker-aware sliding rays. This is a correctness-first ray implementation, not yet Stockfish magic-bitboard tables.
- A native Rust `Position` model with FEN parsing/serialization, side-to-move, castling/en-passant state, legal move filtering, make/unmake, deterministic full-recompute position hashing (not yet Stockfish Zobrist), and perft regression tests. This is a first correctness core, not yet Stockfish’s optimized `Position` implementation.
- Unit tests for square parsing, move encoding, bitboard shifts, perft, UCI move validation, mate-in-one, and mate-score TT normalization.

### Not yet ported from Stockfish 19 Lite

- Stockfish's exact `Position` state model, incremental Zobrist keys, repetition handling, and optimized make/unmake internals. The Rust prototype currently recomputes a deterministic hash and does not implement repetition detection.
- Stockfish's optimized legal move generator, magic/pext attack tables, move picker and history/countermove heuristics. The new Position module is a correctness-first independent implementation, not a translation of Stockfish internals.
- The Lite NNUE weight decoder, feature transformer, accumulator, feature extraction, and inference kernels. The exact 1,166,381-byte network is preserved under `networks/`, and its container/version/network/transformer headers are validated in Rust; the actual tensor payload is not yet decoded or evaluated.
- Stockfish's production search stack, time manager, threading model, and complete UCI option behavior.

The current search executable now uses the in-repository native Rust Position and legal-move code, with a simplified material/positional evaluator. The search is still an independent early implementation, not a faithful translation of Stockfish's search heuristics or NNUE. **Do not compare its playing strength to Stockfish 19 Lite as if they were equivalent.**

## Porting milestones

1. **Rust foundation** - primitive types, packed moves, bitboards, attack generation, position state, make/unmake, and correctness tests. (Partially implemented; native position core exists, but broader perft and differential validation are still required.)
2. **Position core** - port board state, attacks, make/unmake, legal moves, castling, en passant, hashing, and repetition. (Native board rules and legal moves now power the UCI/search executable; Stockfish-equivalent incremental hashing, repetition, and optimized movegen remain outstanding.)
3. **Lite NNUE** - finish decoding the exact Lite network layers, reproduce feature extraction and accumulator updates, implement inference; validate evaluations against the reference engine.
4. **Search parity** - port move ordering, pruning, extensions, transposition-table semantics, time management, and UCI behavior.
5. **Performance and strength validation** - compare identical positions and time controls, then run large paired-game tests.

A milestone is not complete merely because it compiles. It must pass targeted regression tests and differential checks against the pinned reference build.

## Validation rules

- `cargo fmt --all`
- `cargo test --release`
- `cargo clippy --all-targets -- -D warnings`
- Perft on standard test positions, including castling, promotions, checks, and en passant.
- Differential UCI tests against the exact Stockfish.js 19.0.1 Lite single-threaded reference.
- Strength claims require paired-game testing; nodes per second alone is not a measure of playing strength.

## License and attribution

The upstream Stockfish and Stockfish.js engine code is GPL-3.0. The corresponding license is included at `../LICENSES/Stockfish-COPYING.txt`. This Rust implementation is distributed under GPL-3.0-or-later. See the upstream projects for authorship and full source history:

- https://github.com/nmrugg/stockfish.js/tree/v19.0.1
- https://github.com/official-stockfish/Stockfish/tree/sf_19
