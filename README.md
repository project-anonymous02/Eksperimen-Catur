# Eksperimen-Catur

Repository ini berisi dua bagian yang terpisah:

1. **Engine Chess website** memakai build referensi asli **Stockfish.js 19.0.1 Lite WASM**. Engine berjalan di server (Vercel Function), bukan di browser pengunjung.
2. **`rust-engine/`** adalah eksperimen porting Stockfish ke Rust yang masih dalam pengembangan. Port Rust tidak dipakai oleh website.

## Engine asli

- `engine/stockfish-19-lite-single.js` + `engine/stockfish-19-lite-single.wasm`: Stockfish.js 19.0.1 Lite single-threaded reference build.
- `engine/package.json`: menetapkan wrapper upstream sebagai CommonJS agar bisa dijalankan oleh Node dalam repository ESM.
- `LICENSES/Stockfish-COPYING.txt`: lisensi GPLv3.

## Website: Engine Chess

- Player vs Stockfish dan Stockfish vs Stockfish.
- Satu proses Stockfish dipakai bergantian untuk kedua sisi dalam mode engine-vs-engine, sehingga hash table dapat dipakai ulang.
- Smart time management mengikuti clock dan increment melalui UCI.
- MultiPV candidate lines, WDL telemetry, Hash memory, FEN/PGN, move history, board themes, dan pengaturan tampilan.
- Browser hanya mengirim konfigurasi dan langkah. Proses Stockfish WASM dijalankan oleh server.

Jalankan website dari root repository:

```bash
npm install
cd website
npm start
```

Buka `http://localhost:4173`. Detail arsitektur, opsi search, batas runtime Vercel, dan pengujian ada di [`website/README.md`](website/README.md).

## Rust experiment

Kode `rust-engine/` dipertahankan sebagai proyek eksperimen terpisah. Status porting dan gap kompatibilitasnya ada di [`rust-engine/PORTING_STATUS.md`](rust-engine/PORTING_STATUS.md).

## Upstream

- [Stockfish.js v19.0.1](https://github.com/nmrugg/stockfish.js/tree/v19.0.1)
- [Official Stockfish sf_19](https://github.com/official-stockfish/Stockfish/tree/sf_19)

