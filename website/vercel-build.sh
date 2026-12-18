#!/usr/bin/env bash
set -euo pipefail
if ! command -v cargo >/dev/null 2>&1; then
  echo "Rust toolchain missing; installing stable Rust"
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain stable
  source "$HOME/.cargo/env"
fi
cargo build --release --manifest-path rust-engine/Cargo.toml
mkdir -p website/bin
install -m 755 rust-engine/target/release/stockfish-19-lite-rust website/bin/stockfish-19-lite-rust
echo "Built Rust UCI engine for Vercel Function"
