#!/usr/bin/env bash
# Build the ScopeSeal contract and deploy it to Stellar testnet.
# Writes the new contract ID to contract-id.txt (commit that file).
set -euo pipefail
cd "$(dirname "$0")/.."

IDENTITY="${IDENTITY:-scopeseal-deployer}"

if ! stellar keys address "$IDENTITY" >/dev/null 2>&1; then
  echo "Creating and funding testnet identity '$IDENTITY'…"
  stellar keys generate "$IDENTITY" --network testnet --fund
fi

echo "Building contract…"
stellar contract build

WASM=target/wasm32v1-none/release/scopeseal.wasm
echo "Deploying $WASM to testnet…"
ID=$(stellar contract deploy --wasm "$WASM" --source-account "$IDENTITY" --network testnet --alias scopeseal)
echo "$ID" > contract-id.txt
echo "Deployed. Contract ID: $ID"
echo "https://stellar.expert/explorer/testnet/contract/$ID"
