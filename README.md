# Eksperimen Catur — Stockfish 19 Lite

Repository ini menyimpan build **Stockfish.js 19.0.2 Lite, single-threaded** dalam format WebAssembly. Ini adalah build JavaScript/WebAssembly untuk browser atau runtime yang mendukung WebAssembly, bukan binary native Android/ARM64.

## Isi

- `engine/stockfish-19-lite-single.js` — worker JavaScript Stockfish.
- `engine/stockfish-19-lite-single.wasm` — modul WebAssembly yang dipakai worker.
- `LICENSES/Stockfish-COPYING.txt` — teks lisensi GPL-3.0.
- `SHA256SUMS` — checksum SHA-256 untuk verifikasi file engine.

## Sumber upstream

- Release: https://github.com/nmrugg/stockfish.js/releases/tag/v19.0.2
- Project: https://github.com/nmrugg/stockfish.js
- Upstream Stockfish: https://github.com/official-stockfish/Stockfish

File engine didistribusikan di bawah **GNU General Public License v3.0 (GPL-3.0)**. Lihat `LICENSES/Stockfish-COPYING.txt` untuk teks lisensi. Hak cipta dan atribusi tetap milik Stockfish.js, Chess.com, Stockfish contributors, serta kontributor neural network terkait. Repository ini tidak mengklaim kepemilikan atas engine.

## SHA-256

```text
2ecba87750dc4dbd47085c1975610980f0cedba87ebab2e47a91f43ba5c3404c  stockfish-19-lite-single.js
ee4f115bdb2d32cadf96cada104a05b5ec257d7ad6f57582190b49bc71f096de  stockfish-19-lite-single.wasm
```
