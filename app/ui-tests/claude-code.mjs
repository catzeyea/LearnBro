// Claude Code (Abo) in den Einstellungen: nicht installiert, nicht angemeldet, Modell wählen und übernehmen.
import assert from "node:assert/strict";
import { start } from "./harness.mjs";

const out = process.argv[2] ?? "/tmp/shots";
const t = await start();
const cc = (o) => `window.__PROV = "claude-code"; window.__CC = Object.assign({ program: "claude", installed: true, version: "9.9.9 (Claude Code)", error: null, logged_in: true, method: "claude.ai", subscription: true, model: null, effort: null, active: false,
  aliases: [["sonnet", "Sonnet: für leichtere Aufgaben"], ["opus", "Opus: Empfehlung"], ["haiku", "Haiku: schnell"], ["fable", "Fable: stärkstes Modell"]], efforts: ["low", "medium", "high", "xhigh", "max"] }, ${JSON.stringify(o)});`;

let page = await t.page({ handlers: cc({ installed: false, version: null, logged_in: false, error: "claude nicht gefunden" }) });
await page.goto(`${t.base}/#einstellungen`);
await page.waitForSelector("text=Claude Code wurde nicht gefunden");
let txt = await page.textContent(".setup");
assert.match(txt, /Installiere Claude Code/);
assert.match(txt, /Ein Abo allein gibt keinen API-Zugang/);
await page.screenshot({ path: `${out}/claude-code-fehlt.png` });

page = await t.page({ handlers: cc({ logged_in: false, method: "none", subscription: false }) });
await page.goto(`${t.base}/#einstellungen`);
await page.waitForSelector("text=noch nicht angemeldet");
assert.equal(await page.locator("#cc-model").count(), 0);

page = await t.page({ handlers: cc({ logged_in: true, method: "api_key", subscription: false }) });
await page.goto(`${t.base}/#einstellungen`);
await page.waitForSelector("text=nicht über ein Abo");

page = await t.page({ handlers: cc({}) });
await page.goto(`${t.base}/#einstellungen`);
await page.waitForSelector("#cc-model");
assert.match(await page.textContent(".setup"), /Angemeldet mit deinem Claude-Abo/);
await page.screenshot({ path: `${out}/claude-code-bereit.png` });
await page.selectOption("#cc-model", "sonnet");
await page.selectOption("#cc-effort", "high");
await page.click("button:has-text('Übernehmen und verwenden')");
await page.waitForFunction(() => window.__CALLS.some((c) => c[0] === "claude_code_apply"));
const calls = await page.evaluate(() => window.__CALLS);
assert.deepEqual(calls.find((c) => c[0] === "claude_code_apply")[1], { model: "sonnet", effort: "high" });
await page.waitForSelector("text=wird verwendet");
await t.close();
assert.deepEqual(t.errors, []);
console.log("Claude-Code-Panel ok");
