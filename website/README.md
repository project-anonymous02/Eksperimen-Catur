# Engine Chess

A responsive chess interface for the experimental Stockfish 19 Lite Rust project.

## Requirements

- Rust stable toolchain
- Node.js 20+
- Modern browser with WebSocket support
- Internet connection for chess.js and Wikimedia Commons piece SVGs

## Run locally

From the repository root:

    cargo build --release --manifest-path rust-engine/Cargo.toml
    cd website
    npm start

Open http://localhost:4173.

The local bridge starts one native Rust UCI process for player-vs-engine, or two independent Rust UCI processes for engine-vs-engine. The browser does not download or execute a native binary. The bridge binds to loopback only and accepts browser connections only from localhost origins.

## Time controls

Adaptive mode forwards both remaining clocks and increments with UCI go wtime / btime / winc / binc. The Rust engine derives its search budget from the side-to-move clock and increment, accounting for configured move overhead. As remaining time decreases, the engine's calculation budget decreases too. Fixed move-time mode is capped by the lower remaining clock; fixed-depth mode is an explicit override. Unlimited mode uses a bounded default depth rather than searching forever.

## Current engine status

This UI is connected to the repository's native Rust UCI prototype. The project is still a work in progress: the bundled NNUE file is not yet loaded for inference, and the evaluator/search are not yet equivalent to official Stockfish 19 Lite. Unsupported Elo limiting, MultiPV, skill-level, and NNUE toggles are intentionally not shown as working controls.

## Tests

    npm test
    node --check server.js
    node --check public/app.js

## Piece artwork

The Colin M.L. Burnett (Cburnett) piece artwork is sourced from Wikimedia Commons and used under CC BY-SA 3.0. Attribution details are in ATTRIBUTION.md.

## Deploy to Vercel

The repository root is the Vercel project root. The Vercel build compiles the native Rust engine and publishes website/public as the static output. The /api/engine WebSocket Function launches one or two Rust UCI processes per match. Vercel Functions have a maximum invocation duration, so very long live matches can disconnect when the platform ends the WebSocket invocation; restart the match to reconnect. The browser UI and engine must both be deployed from the same commit.

The hosted engine binary is built for Vercel's Linux runtime during deployment and bundled into the WebSocket Function. This is not a persistent dedicated engine server; concurrency is limited by the Vercel plan and function resources.

### Server-side execution and parallel search

The browser does not download or execute the chess engine. It sends game configuration and UCI moves to /api/engine; the Vercel Function launches the native Rust process and streams its search information and best move back over WebSocket. The Threads UCI option performs parallel root-move search in the Rust engine. Auto uses the CPU quota reported inside the Vercel Function. In Engine-vs-Engine mode that budget is divided between the two engine processes. Manual thread counts are capped to the available server CPU budget; selecting a larger number cannot create extra Vercel vCPUs.
