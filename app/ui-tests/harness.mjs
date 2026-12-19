// Gemeinsamer Aufbau für die UI-Tests: statischer Server + Chromium + Mock.
import { createRequire } from "node:module";
import { createServer } from "node:http";
import { readFile } from "node:fs/promises";
import { extname, join, normalize } from "node:path";
import { fileURLToPath } from "node:url";

const { chromium } = createRequire(import.meta.url)("playwright");
const root = fileURLToPath(new URL("../ui/", import.meta.url));
const mockSrc = await readFile(fileURLToPath(new URL("./mock.js", import.meta.url)), "utf8");
const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css" };

export async function start() {
  const server = createServer(async (req, res) => {
    try {
      const p = normalize(decodeURIComponent(req.url.split("?")[0])).replace(/^(\.\.[/\\])+/, "");
      const file = join(root, p === "/" ? "index.html" : p);
      res.setHeader("content-type", types[extname(file)] ?? "text/plain");
      res.end(await readFile(file));
    } catch { res.statusCode = 404; res.end("nicht gefunden"); }
  }).listen(0);
  const base = `http://127.0.0.1:${server.address().port}`;
  const browser = await chromium.launch();
  const errors = [];
  return {
    base, errors,
    async page({ scenario = "lernen", theme = "light", width = 1000, height = 700, handlers = "", onboarding = false } = {}) {
      const ctx = await browser.newContext({ viewport: { width, height }, colorScheme: theme });
      const page = await ctx.newPage();
      page.on("pageerror", (e) => errors.push(e.message));
      page.on("console", (m) => { if (m.type() === "error") errors.push(m.text()); });
      await page.addInitScript(`window.__SCENARIO=${JSON.stringify(scenario)};${handlers}`);
      if (!onboarding) await page.addInitScript(`try { localStorage.setItem("lb.onboarding.gesehen", "1"); } catch {}`);
      await page.addInitScript(mockSrc);
      return page;
    },
    async close() { await browser.close(); server.close(); },
  };
}
