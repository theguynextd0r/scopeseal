// ScopeSeal end-to-end demo on Stellar testnet.
//
// Three fresh testnet accounts play the roles:
//   Acme  - the client that owns the systems
//   Tola  - the penetration tester
//   SOC   - a security analyst who only checks authorizations
//
// Engagement A: normal flow (create + escrow, accept, checks, report, approve).
// Engagement B: emergency stop, then auto-payment after the review period.
//
// Usage: npm run demo   (Node 18+, internet; no keys or secrets needed)

import { createHash } from "node:crypto";
import { readFileSync, existsSync } from "node:fs";
import { Asset, Keypair, Networks, contract } from "@stellar/stellar-sdk";

const RPC_URL = process.env.RPC_URL || "https://soroban-testnet.stellar.org";
const FRIENDBOT = process.env.FRIENDBOT_URL || "https://friendbot.stellar.org";
const PASSPHRASE = Networks.TESTNET;
const EXPLORER = "https://stellar.expert/explorer/testnet";

const XLM = 10_000_000n;
const PAYMENT = 100n * XLM;
const REVIEW_SECS = 20n; // short so the demo can show auto-release

const TERMS = `Rules of engagement: Acme external web pentest.
Scope: app.acme.test, 203.0.113.10. No DoS. No social engineering.
Signed by Acme CISO.`;
const REPORT = "Pentest report: 2 high, 3 medium findings. (Report text stays private; only its hash goes on-chain.)";

function contractId() {
  if (process.env.CONTRACT_ID) return process.env.CONTRACT_ID.trim();
  if (existsSync("contract-id.txt")) return readFileSync("contract-id.txt", "utf8").trim();
  console.error("No contract ID. Set CONTRACT_ID or run scripts/deploy.sh first.");
  process.exit(1);
}

const sha256 = (text) => createHash("sha256").update(text).digest();
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const now = () => BigInt(Math.floor(Date.now() / 1000));

async function fund(kp) {
  for (let attempt = 1; attempt <= 3; attempt++) {
    const res = await fetch(`${FRIENDBOT}?addr=${kp.publicKey()}`);
    if (res.ok) return;
    await sleep(2000 * attempt);
  }
  throw new Error(`Friendbot could not fund ${kp.publicKey()}`);
}

async function clientFor(kp, id) {
  const { signTransaction, signAuthEntry } = contract.basicNodeSigner(kp, PASSPHRASE);
  return contract.Client.from({
    contractId: id,
    networkPassphrase: PASSPHRASE,
    rpcUrl: RPC_URL,
    publicKey: kp.publicKey(),
    signTransaction,
    signAuthEntry,
  });
}

let txCount = 0;
async function send(who, label, assembled) {
  const sent = await assembled.signAndSend();
  const hash = sent.sendTransactionResponse?.hash;
  txCount++;
  console.log(`  ✓ ${who.padEnd(5)} ${label.padEnd(34)} ${EXPLORER}/tx/${hash}`);
  return sent.result;
}

const ICON = { Authorized: "🟢", Revoked: "🛑" };
async function soc(socClient, id, tester, target, expected) {
  const { result } = await socClient.check({ id, tester, target });
  const tag = result.tag;
  console.log(`  ${ICON[tag] ?? "🔴"} SOC   check ${target.padEnd(16)} → ${tag}`);
  if (tag !== expected) throw new Error(`Expected ${expected}, got ${tag}`);
}

async function main() {
  const id = contractId();
  const token = Asset.native().contractId(PASSPHRASE);
  console.log(`\nScopeSeal demo on Stellar testnet`);
  console.log(`Contract: ${EXPLORER}/contract/${id}\n`);

  const [acmeKp, tolaKp, socKp] = [Keypair.random(), Keypair.random(), Keypair.random()];
  console.log("1. Creating and funding 3 testnet accounts (Friendbot)…");
  await Promise.all([acmeKp, tolaKp, socKp].map(fund));
  console.log(`  Acme (client)  ${acmeKp.publicKey()}`);
  console.log(`  Tola (tester)  ${tolaKp.publicKey()}`);
  console.log(`  SOC  (analyst) ${socKp.publicKey()}`);
  const [acme, tola, socC] = await Promise.all([acmeKp, tolaKp, socKp].map((k) => clientFor(k, id)));
  const tester = tolaKp.publicKey();

  const newEngagement = async (label) =>
    send(
      "Acme",
      label,
      await acme.create({
        client: acmeKp.publicKey(),
        tester,
        token,
        payment: PAYMENT,
        scope: ["app.acme.test", "203.0.113.10"],
        terms_hash: sha256(TERMS),
        starts_at: now() - 60n,
        ends_at: now() + 3600n,
        review_secs: REVIEW_SECS,
      }),
    );

  console.log("\n2. Engagement A: Acme signs permission-to-test and locks 100 XLM");
  const a = await newEngagement("create + lock payment");
  console.log(`    engagement id: ${a}, terms hash: ${sha256(TERMS).toString("hex").slice(0, 16)}…`);
  await soc(socC, a, tester, "app.acme.test", "NotAccepted");

  console.log("\n3. Tola accepts the rules of engagement");
  await send("Tola", "accept", await tola.accept({ id: a }));

  console.log("\n4. Suspicious traffic! The SOC checks if it's authorized");
  await soc(socC, a, tester, "app.acme.test", "Authorized");
  await soc(socC, a, tester, "203.0.113.10", "Authorized");
  await soc(socC, a, tester, "mail.acme.test", "OutOfScope");
  const found = (await socC.find({ tester, target: "203.0.113.10" })).result;
  console.log(`    lookup by tester + target → engagement ${found}`);

  console.log("\n5. Tola submits the report hash; Acme approves; payment released");
  await send("Tola", "submit_report (sha256)", await tola.submit_report({ id: a, report_hash: sha256(REPORT) }));
  await soc(socC, a, tester, "app.acme.test", "Completed");
  await send("Acme", "approve → pay Tola", await acme.approve({ id: a }));

  console.log("\n6. Engagement B: emergency stop");
  const b = await newEngagement("create + lock payment");
  await send("Tola", "accept", await tola.accept({ id: b }));
  await soc(socC, b, tester, "app.acme.test", "Authorized");
  await send("Acme", "revoke (emergency stop)", await acme.revoke({ id: b }));
  await soc(socC, b, tester, "app.acme.test", "Revoked");

  console.log("\n7. Tola reports work done before the stop. Acme goes silent…");
  await send("Tola", "submit_report (sha256)", await tola.submit_report({ id: b, report_hash: sha256(REPORT + " B") }));
  for (let attempt = 1; ; attempt++) {
    try {
      await send("SOC", "claim → auto-pay after review", await socC.claim({ id: b }));
      break;
    } catch (e) {
      if (!String(e?.message ?? e).includes("Error(Contract, #9)") || attempt > 12) throw e;
      console.log(`    review period still open, waiting… (${attempt})`);
      await sleep(5000);
    }
  }

  const [ea, eb] = [(await socC.get({ id: a })).result, (await socC.get({ id: b })).result];
  console.log("\n8. Final on-chain state");
  console.log(`  engagement ${a}: ${ea.status.tag}   engagement ${b}: ${eb.status.tag}`);
  if (ea.status.tag !== "Paid" || eb.status.tag !== "Paid") throw new Error("Unexpected final state");
  console.log(`\n✅ Demo complete: ${txCount} testnet transactions.`);
  console.log(`   Look up engagement ${a} in the web checker: npm run web\n`);
}

main().catch((e) => {
  console.error("\n❌ Demo failed:", e?.message ?? e);
  process.exit(1);
});
