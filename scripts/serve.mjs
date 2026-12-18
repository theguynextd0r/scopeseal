// Tiny static server for the ScopeSeal web page. No dependencies.
// Usage: npm run web   then open http://localhost:5173
import { createServer } from "node:http";
import { readFile } from "node:fs/promises";
import { join, extname, normalize } from "node:path";

const PORT = Number(process.env.PORT || 5173);
const ROOT = new URL("..", import.meta.url).pathname;
const TYPES = { ".html": "text/html; charset=utf-8", ".txt": "text/plain; charset=utf-8", ".png": "image/png" };

createServer(async (req, res) => {
  const path = new URL(req.url, "http://x").pathname;
  const file = path === "/contract-id.txt" ? "contract-id.txt" : join("docs", normalize(path === "/" ? "index.html" : path));
  if (file.includes("..")) return res.writeHead(400).end();
  try {
    const body = await readFile(join(ROOT, file));
    res.writeHead(200, { "content-type": TYPES[extname(file)] || "application/octet-stream" }).end(body);
  } catch {
    res.writeHead(404).end("Not found");
  }
}).listen(PORT, () => console.log(`ScopeSeal web: http://localhost:${PORT}`));
