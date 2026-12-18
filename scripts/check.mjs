// Command-line authorization check for SOC analysts and scripts.
//
// Usage:
//   npm run check -- <tester-address> <target>          find any active authorization
//   npm run check -- <tester-address> <target> <id>     check one engagement
//
// Exit code 0 = authorized, 2 = not authorized, 1 = error.

import { readFileSync, existsSync } from "node:fs";
import { Networks, contract } from "@stellar/stellar-sdk";

const RPC_URL = process.env.RPC_URL || "https://soroban-testnet.stellar.org";
const id = process.env.CONTRACT_ID?.trim() ||
  (existsSync("contract-id.txt") ? readFileSync("contract-id.txt", "utf8").trim() : "");
const [tester, target, engagement] = process.argv.slice(2);

if (!id || !tester || !target) {
  console.error("Usage: npm run check -- <tester-address> <target> [engagement-id]");
  process.exit(1);
}

try {
  const c = await contract.Client.from({ contractId: id, networkPassphrase: Networks.TESTNET, rpcUrl: RPC_URL });
  if (engagement !== undefined) {
    const { result } = await c.check({ id: BigInt(engagement), tester, target });
    console.log(`${result.tag === "Authorized" ? "🟢" : "🔴"} ${result.tag}`);
    process.exit(result.tag === "Authorized" ? 0 : 2);
  }
  const { result } = await c.find({ tester, target });
  if (result === undefined || result === null) {
    console.log(`🔴 No active authorization for ${tester} on ${target}`);
    process.exit(2);
  }
  const { result: e } = await c.get({ id: result });
  console.log(`🟢 Authorized by engagement ${result}`);
  console.log(`   client: ${e.client}`);
  console.log(`   window: ${new Date(Number(e.starts_at) * 1000).toISOString()} → ${new Date(Number(e.ends_at) * 1000).toISOString()}`);
  console.log(`   scope:  ${e.scope.join(", ")}`);
  process.exit(0);
} catch (err) {
  console.error("Error:", err?.message ?? err);
  process.exit(1);
}
