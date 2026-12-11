// KI einrichten: Ollama-Modelle wählen, Such-Modell laden, Claude-Key prüfen.
import assert from "node:assert/strict";
import { start } from "./harness.mjs";

const out = process.argv[2] ?? "/tmp/shots";
const t = await start();
const page = await t.page();
await page.goto(`${t.base}/#einstellungen`);
await page.waitForSelector("text=Lokale KI einrichten");
await page.waitForSelector("text=Such-Modell laden");
await page.screenshot({ path: `${out}/ki-ollama.png`, fullPage: true });
await page.selectOption("select[aria-label='Chat-Modell']", "qwen3:8b");
await page.click("button:has-text('Übernehmen')");
await page.waitForSelector("text=Gespeichert.");
let calls = await page.evaluate(() => window.__CALLS);
assert.deepEqual(calls.find((c) => c[0] === "ollama_apply")[1], { model: "qwen3:8b", embedModel: null });
// Claude
await page.click(".prov[data-provider=claude] button:first-child");
await page.waitForSelector("h3:has-text('Claude über API-Key')");
await page.fill("#ckey", "falsch");
await page.click("button:has-text('Prüfen und speichern')");
await page.waitForSelector("text=Der Key wurde abgelehnt");
assert.equal(await page.inputValue("#ckey"), "", "Key-Feld wird geleert");
await page.screenshot({ path: `${out}/ki-claude.png`, fullPage: true });
await t.close();
assert.deepEqual(t.errors, []);
console.log("KI-Einrichten-Ablauf ok");
