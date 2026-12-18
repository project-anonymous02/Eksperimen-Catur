# Eksperimen Catur

Eksperimen engine dan proyek catur.

## Engine yang tersedia

### Stockfish.js 19 Lite (baseline)
- engine/stockfish-19-lite-single.js
- engine/stockfish-19-lite-single.wasm
- Build WebAssembly single-threaded dari upstream Stockfish.js 19.0.2.
- Lisensi upstream: GPL-3.0.

### Rust Search Engine (eksperimental)
Lihat rust-engine/README.md. Ini implementasi engine UCI mandiri dalam Rust untuk eksperimen algoritma pencarian, bukan konversi resmi atau port setara Stockfish 19. Stockfish.js tetap disimpan sebagai baseline pembanding.

## Sumber upstream
- https://github.com/nmrugg/stockfish.js/releases/tag/v19.0.2
- https://github.com/official-stockfish/Stockfish

## Lisensi
Lihat LICENSES/Stockfish-COPYING.txt untuk lisensi Stockfish yang didistribusikan di repository ini. Implementasi Rust eksperimental mengikuti GPL-3.0-or-later.
