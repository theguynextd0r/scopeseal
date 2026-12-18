# AGENTS.md

Short guide for AI agents and judges running this repo.

Live website and demo: https://theguynextd0r.github.io/scopeseal/

## One command demo (Node 18+ only)

```bash
npm install && npm run demo
```

- Uses the contract ID in `contract-id.txt` (Stellar testnet).
- Creates and funds fresh testnet accounts with Friendbot. No secrets or env vars are needed.
- Success: the script ends with `✅ Demo complete` and prints a Stellar Expert link for every transaction.
- It exits with code 1 if any step or expected verdict fails.

## Other commands

| Command | Needs | Does |
|---|---|---|
| `cargo test` | Rust stable | 9 contract unit tests |
| `npm run check -- <tester> <target> [id]` | Node | CLI authorization check. Exit 0 = authorized, 2 = not, 1 = error |
| `npm run web` | Node | Website (landing page, live demo, verifier) at http://localhost:5173 |
| `./scripts/deploy.sh` | Rust, `wasm32v1-none`, Stellar CLI | Builds and deploys a new contract to testnet and rewrites `contract-id.txt` |

## Env vars (all optional)

`CONTRACT_ID`, `RPC_URL`, `FRIENDBOT_URL`, `PORT`. See `.env.example`.

## Code map

- `contracts/scopeseal/src/lib.rs`: contract (`create`, `accept`, `cancel`, `revoke`, `submit_report`, `approve`, `claim`, `reclaim`, `check`, `find`, `get`)
- `contracts/scopeseal/src/test.rs`: unit tests
- `scripts/demo.mjs`: end-to-end testnet demo using `@stellar/stellar-sdk` `contract.Client`
- `scripts/check.mjs`: CLI checker
- `docs/index.html`: website with live demo and verifier (loads the SDK from jsDelivr); served by GitHub Pages

## Gotchas

- If Friendbot is rate-limited, wait a minute and re-run.
- `Error(Contract, #9)` means `ReviewPeriodOpen`; the demo retries it automatically while it waits.
- Scope matching is exact-string (no wildcards or CIDR yet).
