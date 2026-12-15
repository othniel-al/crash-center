#!/usr/bin/env bash
# Install build dependencies on Ubuntu/Xubuntu.
set -euo pipefail
sudo apt-get update
sudo apt-get install -y build-essential pkg-config libgtk-3-dev curl
if ! command -v cargo >/dev/null 2>&1; then
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
  echo 'Run:  . "$HOME/.cargo/env"'
fi
