#!/usr/bin/env bash
# Installs everything ScopeSeal needs: wasm target, Stellar CLI, npm packages.
set -euo pipefail
rustup target add wasm32v1-none
if ! command -v stellar >/dev/null; then
  curl -L --proto '=https' --tlsv1.2 -sSf https://raw.githubusercontent.com/cargo-bins/cargo-binstall/main/install-from-binstall-release.sh | bash
  cargo binstall -y stellar-cli || cargo install --locked stellar-cli
fi
npm install
echo "Setup done. Try: npm test   then   npm run demo"
