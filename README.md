<p align="center">
  <img src="docs/logo.png" width="120" alt="ScopeSeal logo">
</p>

<h1 align="center">ScopeSeal</h1>

<p align="center">
  <b>Tamper-proof permission-to-test records for penetration tests, with the tester's payment held in escrow, on Stellar.</b>
</p>

<p align="center">
  <a href="https://theguynextd0r.github.io/scopeseal/"><b>🌐 Website &amp; live demo</b></a> ·
  <a href="#how-to-run">How to run</a> ·
  <a href="https://stellar.expert/explorer/testnet/contract/CBFYQ2Q7AHU4RGZREE5DMG3T424DE2AIUC3DYMJMIFRJKWFQ5KMBUBNO">Contract on Stellar Expert</a>
</p>

<p align="center">
  <img src="docs/social-preview.png" width="720" alt="ScopeSeal: verify in seconds, emergency stop, escrowed pay">
</p>

Built for *Stellar Hacks: Full Orbit* (December 2026). All code in this repo was written during the hackathon, starting 18 Dec 2026.

## The problem

Before a penetration tester attacks a company's systems, they need **written permission** from someone with authority over those systems: the authorization letter, or "permission to test". Without it, a pentest is legally indistinguishable from an attack. In practice that permission is a PDF passed around by email, and several things keep going wrong:

- **The SOC can't verify it fast.** At 2 AM, a security analyst sees scanning against `app.example.com`. Is it the hired tester or a real attacker? The letter is in someone's inbox.
- **Scope arguments.** "That host wasn't in scope." "Yes it was." PDFs get edited, versions get mixed up, and dates get disputed.
- **No clean emergency stop.** When testing breaks something, there's no single, timestamped record of the moment authorization was pulled.
- **Testers chase payment.** Freelance and small-firm testers often deliver the report and then wait weeks to be paid.

## What ScopeSeal does

ScopeSeal puts the authorization itself on Stellar as a Soroban smart contract record:

1. **The client creates an engagement.** It names the tester's address, the **exact targets** in scope, the **testing window**, and the **SHA-256 of the full signed rules-of-engagement document**. The tester's payment is locked in escrow in the same transaction.
2. **The tester accepts the terms** with their own signature. Both parties have now signed on-chain.
3. **Anyone can verify, instantly:** *"May tester G… test `203.0.113.10` right now?"* The answer is `Authorized`, `OutOfScope`, `Revoked`, `Expired`, `NotStarted` and so on. You can check from the website, the CLI (`npm run check`, which returns exit codes for scripts and SOAR playbooks) or another contract.
4. **Emergency stop.** The client can `revoke` at any moment, and every check after that says `Revoked`, with a timestamp.
5. **Report and payment.** The tester submits the **report's SHA-256**; the report itself stays private. The client approves and the escrow pays the tester. If the client goes silent, payment releases automatically after the review period. If the tester never reports, the client can reclaim the escrow after the window ends.

### Who it's for

- **Penetration testers and red teams:** legal proof of authorization that can't be lost or disputed, and guaranteed payment.
- **SOC analysts and incident responders:** a one-click answer to "is this traffic authorized?"
- **CISOs, IT managers and auditors:** a tamper-proof audit trail of who authorized what, when, for which assets, and when it was stopped.
- **Hosting providers and ISP abuse desks:** a way to verify a tester's claim of authorization before acting on an abuse report.

## Live on Stellar testnet

| | |
|---|---|
| Contract ID | `CBFYQ2Q7AHU4RGZREE5DMG3T424DE2AIUC3DYMJMIFRJKWFQ5KMBUBNO` ([Stellar Expert](https://stellar.expert/explorer/testnet/contract/CBFYQ2Q7AHU4RGZREE5DMG3T424DE2AIUC3DYMJMIFRJKWFQ5KMBUBNO)) |
| Example demo run | Every transaction from a full run, with Stellar Expert links: [demo-output.txt](demo-output.txt) |

The contract ID is also in [`contract-id.txt`](contract-id.txt), which the demo and CLI read automatically.

## How to run

You need **Node.js 18+** and internet access. No wallet, keys or Rust are needed to run the demo against the deployed contract.

```bash
git clone <this repo>
cd scopeseal
npm install
npm run demo
```

`npm run demo` creates 3 fresh testnet accounts with Friendbot:
- **Acme**, the client
- **Tola**, the pentester
- **SOC**, an analyst who only runs checks

It then acts out two engagements with real testnet transactions, 9 in total:
- **Engagement A, the normal flow:** Acme signs and locks 100 XLM. The SOC sees `NotAccepted`, then `Authorized` after Tola accepts, and `OutOfScope` for a host that isn't listed. Tola submits the report hash, and Acme approves the payment.
- **Engagement B, the emergency stop:** Acme revokes, and the SOC immediately sees `Revoked`. Tola reports the work done so far, Acme stays silent, and the payment releases automatically after the review period.

Every transaction prints a Stellar Expert link. The full run takes about 1–2 minutes.

### Website and live demo

**https://theguynextd0r.github.io/scopeseal/** hosts the full website. Its **live demo** lets you play the client, tester and SOC analyst yourself. Every button sends a real transaction to the contract on Stellar testnet, and no wallet is needed (the page creates free test accounts). It also has a **verifier** for any tester and target. The site is a single static page in [`docs/`](docs/), served by GitHub Pages.

To run it locally:

```bash
npm run web            # http://localhost:5173
```

### Check an authorization from the command line

```bash
npm run check -- <tester-address> <target>    # CLI: exit 0 = authorized, 2 = not
npm run check -- <tester-address> <target> <engagement-id>
```

### Contract tests

Needs Rust (stable).

```bash
cargo test             # 9 unit tests
```

### Deploy your own copy (optional)

Needs Rust, the `wasm32v1-none` target and the [Stellar CLI](https://developers.stellar.org/docs/tools/cli).

```bash
./scripts/deploy.sh    # builds, deploys to testnet, writes contract-id.txt
```

### Easiest: GitHub Codespaces

Click **Code → Codespaces → Create codespace**. [`.devcontainer/setup.sh`](.devcontainer/setup.sh) installs Rust, the wasm target, the Stellar CLI and npm packages.

### Environment variables

All are optional; see [`.env.example`](.env.example). There are **no secrets**. Demo accounts are generated fresh on each run.

| Variable | Default |
|---|---|
| `CONTRACT_ID` | value in `contract-id.txt` |
| `RPC_URL` | `https://soroban-testnet.stellar.org` |
| `FRIENDBOT_URL` | `https://friendbot.stellar.org` |
| `PORT` | `5173` (local website) |

## Contract API

[`contracts/scopeseal/src/lib.rs`](contracts/scopeseal/src/lib.rs). Every state-changing call is signed by the party named in the engagement; the contract reads who that is from storage, so nobody can act for someone else.

| Function | Signed by | What it does |
|---|---|---|
| `create(client, tester, token, payment, scope, terms_hash, starts_at, ends_at, review_secs) -> u64` | client | Records the engagement and locks the payment |
| `accept(id)` | tester | Accepts the rules of engagement |
| `cancel(id)` | client | Cancels before acceptance and refunds |
| `revoke(id)` | client | Emergency stop |
| `submit_report(id, report_hash)` | tester | Ends testing and records the report hash |
| `approve(id)` | client | Pays the tester |
| `claim(id)` | anyone | Pays the tester once the review period has passed |
| `reclaim(id)` | client | Refunds the escrow if no report arrived by window end + review period |
| `check(id, tester, target) -> Verdict` | read-only | Returns `Authorized`, `OutOfScope`, `WrongTester`, `NotAccepted`, `NotStarted`, `Expired`, `Revoked`, `Completed`, `Cancelled` or `NotFound` |
| `find(tester, target) -> Option<u64>` | read-only | Finds an engagement that authorizes this tester on this target now |
| `get(id)`, `engagements_of(tester)`, `count()` | read-only | Full records |

Events: `created`, `accepted`, `revoked`, `reported`, `paid` (with `auto` for review-period releases) and `refunded`, so a SIEM or indexer can follow every authorization change.

### Tests

[`contracts/scopeseal/src/test.rs`](contracts/scopeseal/src/test.rs) covers:
- The full happy path, including escrow balances.
- Out-of-scope targets and the wrong tester.
- The window expiring.
- Emergency stop followed by automatic payment after client silence, and claiming too early being rejected.
- Cancelling before acceptance, and reclaiming when the tester never reports.
- Double acceptance and reporting before the window opens.
- Invalid engagements.
- A stranger trying to accept, revoke or cancel, which fails without the named party's signature.

CI ([`.github/workflows/ci.yml`](.github/workflows/ci.yml)) runs the tests, builds the wasm and syntax-checks the scripts on every push.

## Honest status: what's real and what isn't

**Real and working on testnet**
- The Soroban contract, including escrow, every state change, and the verdict logic.
- The end-to-end demo with real testnet transactions.
- The website: its live demo sends real testnet transactions, and its verifier and the CLI checker read live testnet data.

**Limits and not built yet**
- **Targets match exactly.** `app.acme.test` doesn't match `www.app.acme.test`, and `203.0.113.10` doesn't match a CIDR range like `203.0.113.0/24`. Wildcard and CIDR matching are next.
- **It proves what was signed, not who signed it in real life.** ScopeSeal shows that a given Stellar address authorized a scope. Linking that address to a real company (domain verification, or a SEP-1 `stellar.toml` on the client's domain) is on the roadmap.
- **There's no dispute process.** If the client thinks a report is poor, there's no arbitration yet; the review period simply ends and the tester is paid.
- **The demo uses native testnet XLM** so judges need no trustlines or faucets. The contract accepts any SEP-41 token (USDC, EURC and so on), but a stablecoin engagement hasn't been run on testnet yet.
- **The website demo uses throwaway test accounts** created in your browser instead of a real wallet. Connecting real wallets (Varial/Freighter, passkeys) is next.
- **The contract is not audited**, so don't use it with real money.
- **This is not legal advice.** ScopeSeal records and proves authorization. Whether that satisfies the law where you work is for your lawyers.

### Roadmap
1. Wildcard and CIDR scope matching.
2. Wallet and passkey signing (Smart Account Kit), so a CISO can sign an engagement with Face ID.
3. Domain-verified clients via SEP-1 `stellar.toml`.
4. Webhook and SIEM integrations, for example auto-tagging alerts from authorized tester IPs.
5. An optional arbitration step for disputed reports.

## Repo layout

```
contracts/scopeseal/   Soroban contract (Rust) and tests
scripts/demo.mjs       one-command end-to-end testnet demo
scripts/check.mjs      CLI authorization check (exit codes for automation)
scripts/deploy.sh      build and deploy to testnet
scripts/serve.mjs      tiny static server for the website
docs/                  website (GitHub Pages): landing page, live demo, verifier
.devcontainer/         GitHub Codespaces setup
AGENTS.md              short run guide for AI agents and judges
```

## License

MIT
