# Eksperimen-Catur

Eksperimen engine catur dengan target port Rust dari **Stockfish 19 Lite single-threaded**.

## Engine

- `engine/stockfish-19-lite-single.js` dan `.wasm`: build referensi upstream Stockfish.js 19.0.2 Lite, dipertahankan untuk differential testing.
- `rust-engine/`: proyek **Stockfish 19 Lite - Rust Version**, masih dalam tahap porting. Belum setara fitur maupun kekuatan dengan engine referensi.

Lihat [`rust-engine/PORTING_STATUS.md`](rust-engine/PORTING_STATUS.md) untuk source pin yang tepat, status modul, dan roadmap porting.

## Upstream

- https://github.com/nmrugg/stockfish.js/tree/v19.0.2
- https://github.com/official-stockfish/Stockfish/tree/sf_19

## License

Stockfish upstream is GPL-3.0. See `LICENSES/Stockfish-COPYING.txt`. The Rust port is GPL-3.0-or-later.
