// Hilfe: geführte KI-Einrichtung (alle Daten synthetisch).
import assert from "node:assert/strict";
import { start } from "./harness.mjs";

const out = process.argv[2] ?? "/tmp/shots";
const t = await start();
const page = await t.page();
await page.goto(`${t.base}/#hilfe`);
await page.waitForSelector("#ki-tutorial");
assert.equal(await page.locator("#navlist li:last-child a#nav-hilfe").count(), 1, "Hilfe steht ganz unten im Menü");
assert.equal(await page.locator("#ki-tutorial .pick").count(), 4);
// Entscheidungshilfe wählt anhand des Rechners (Mock: 16 GB VRAM → lokal)
await page.click("#kihilfe-recommend");
await page.waitForSelector("#kihilfe-panel");
assert.match(await page.textContent("#kihilfe-advice"), /stark genug/);
assert.equal(await page.getAttribute("#kihilfe-ollama", "aria-pressed"), "true");
await page.waitForSelector("#kihilfe-panel >> text=Lokale KI einrichten");
// Claude mit Abo: Panel prüft Claude Code
await page.click("#kihilfe-claude-code");
await page.waitForSelector("#kihilfe-panel >> text=Gefunden");
// Claude mit API-Key
await page.click("#kihilfe-claude");
await page.waitForSelector("#ckey");
// OpenAI
await page.click("#kihilfe-openai");
await page.waitForSelector("#oa-preset");
await page.click("#kihilfe-test");
await page.waitForSelector("#kihilfe-detail .ok");
await page.screenshot({ path: `${out}/hilfe-ki.png`, fullPage: true });
// Ohne passende Grafikkarte: Empfehlung Cloud
const page2 = await t.page({ handlers: "window.__HANDLERS = { ollama_info: () => ({ reachable: true, models: [], vram_gb: 0, ram_gb: 8, gpu: null, slow_warning: true, recommended: null, recommendation_reason: 'x' }) };" });
await page2.goto(`${t.base}/#hilfe`);
await page2.click("#kihilfe-recommend");
await page2.waitForSelector("#kihilfe-panel");
assert.match(await page2.textContent("#kihilfe-advice"), /keine passende Grafikkarte/);
assert.equal(await page2.getAttribute("#kihilfe-claude-code", "aria-pressed"), "true");
assert.deepEqual(t.errors, []);
await t.close();
console.log("ok ki-hilfe");
