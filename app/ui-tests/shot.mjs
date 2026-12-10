// Startet die UI ohne Tauri, mit Mock-Daten, und macht Screenshots.
// Aufruf: node ui-tests/shot.mjs <ausgabeordner> [seite ...]
import { createRequire } from "node:module";
const { chromium } = createRequire(import.meta.url)("playwright");
import { createServer } from "node:http";
import { readFile } from "node:fs/promises";
import { extname, join, normalize } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../ui/", import.meta.url));
const mockSrc = await readFile(fileURLToPath(new URL("./mock.js", import.meta.url)), "utf8");
const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css" };
const server = createServer(async (req, res) => {
  try {
    const p = normalize(decodeURIComponent(req.url.split("?")[0])).replace(/^(\.\.[/\\])+/, "");
    const file = join(root, p === "/" ? "index.html" : p);
    res.setHeader("content-type", types[extname(file)] ?? "text/plain");
    res.end(await readFile(file));
  } catch { res.statusCode = 404; res.end("nicht gefunden"); }
}).listen(0);
const base = `http://127.0.0.1:${server.address().port}`;

const [out = "/tmp/shots", ...pages] = process.argv.slice(2);
const browser = await chromium.launch();
let errors = 0;
for (const [scenario, hash, theme, width] of [
  ["leer", "heute", "light", 1000], ["lernen", "heute", "light", 1000],
  ["lernen", "heute", "dark", 1000], ["fertig", "heute", "light", 1000], ["lernen", "heute", "light", 420],
  ...pages.map((p) => ["lernen", p, "light", 1000]),
]) {
  const ctx = await browser.newContext({ viewport: { width, height: 700 }, colorScheme: theme, deviceScaleFactor: 1 });
  const page = await ctx.newPage();
  page.on("pageerror", (e) => { errors++; console.error("Seitenfehler:", e.message); });
  page.on("console", (m) => { if (m.type() === "error") { errors++; console.error("Konsole:", m.text()); } });
  await page.addInitScript(`window.__SCENARIO=${JSON.stringify(scenario)};`);
  await page.addInitScript(mockSrc);
  await page.goto(`${base}/#${hash}`);
  await page.waitForTimeout(300);
  await page.screenshot({ path: `${out}/${hash}-${scenario}-${theme}-${width}.png` });
  await ctx.close();
}
await browser.close(); server.close();
process.exit(errors ? 1 : 0);
