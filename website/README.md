# Engine Chess

Responsive chess interface powered by the pinned **Stockfish.js 19.0.1 Lite WASM** reference engine. The browser handles the board and controls; the actual Stockfish process runs on the server.

## Runtime architecture

- `engine/stockfish-19-lite-single.js` and `engine/stockfish-19-lite-single.wasm` are the original Stockfish.js 19.0.1 Lite single-threaded build.
- `engine/package.json` marks the upstream wrapper as CommonJS so Node can run it even though the repository root uses ES modules.
- `api/engine.js` starts the original wrapper as a Node child process and streams UCI telemetry and best moves over WebSocket.
- The WASM file is bundled into the Vercel Function with `includeFiles: "engine/**"`.
- The browser does not download or execute the engine WASM. It sends moves and settings to `/api/engine`.
- Engine-vs-engine uses one Stockfish process for both colors. It retains the transposition table between moves and avoids duplicating WASM memory.
- The Rust port under `rust-engine/` is a separate experiment and is not used by this website.

## Run locally

From the repository root, install dependencies, then start the website:

```bash
npm install
cd website
npm start
```

Open `http://localhost:4173`. The local server imports the same API bridge used by Vercel, so local and hosted engine behavior stay aligned.

## Smart search and analysis

- **Smart · Adaptive** passes both clocks and increments to Stockfish UCI. Stockfish allocates search time based on the remaining clock. With an unlimited clock, the configurable fallback budget is used (default 2 seconds per move).
- **Fixed move time** sets a per-move budget and caps it to the remaining side-to-move clock after move overhead.
- **Fixed depth** is an explicit search-depth override.
- **Hash memory** is configurable from 16 to 256 MB (default 64 MB).
- **MultiPV** displays up to three candidate lines. Higher values explore alternatives but divide search effort and can reduce depth on each line.
- **WDL telemetry** shows Stockfish's win/draw/loss model for the engine side to move; it is an engine estimate, not a guaranteed game result.
- The original Lite WASM build advertises one thread. The UI intentionally does not expose a fake multi-thread control.

## Tests

From the repository root:

```bash
npm test
cd website && npm test
```

The API integration test launches the real bundled Stockfish WASM process and verifies UCI startup, MultiPV/WDL output, human-vs-engine play, and one-process engine-vs-engine play.

## Vercel deployment

The repository root is the Vercel project root. The build command validates the pinned JS/WASM assets and JavaScript syntax; it does not compile or launch the Rust engine. The function has a maximum invocation duration of 300 seconds. Long-running matches can still be interrupted by platform invocation limits, so restart a match if the WebSocket disconnects.

## Attribution and license

Stockfish.js is distributed under GPLv3. The upstream project is [nmrugg/stockfish.js](https://github.com/nmrugg/stockfish.js/tree/v19.0.1), based on [official Stockfish](https://github.com/official-stockfish/Stockfish/tree/sf_19). The corresponding license is included in `LICENSES/Stockfish-COPYING.txt`. Board piece artwork attribution is documented in [`ATTRIBUTION.md`](ATTRIBUTION.md).
