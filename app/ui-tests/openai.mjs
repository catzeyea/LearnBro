// OpenAI und kompatible Anbieter in den Einstellungen: Key prüfen, Modelle laden, Modell wählen, lokale Server ohne Key.
import assert from "node:assert/strict";
import { start } from "./harness.mjs";

const out = process.argv[2] ?? "/tmp/shots";
const t = await start();
const page = await t.page({ handlers: 'window.__PROV = "openai";' });
await page.goto(`${t.base}/#einstellungen`);
await page.waitForSelector("#oa-preset");
assert.match(await page.textContent(".setup"), /Alternative, wenn dein Rechner für lokale KI zu schwach ist/);
assert.match(await page.textContent(".setup"), /platform\.openai\.com\/api-keys/);
await page.screenshot({ path: `${out}/openai-start.png` });
// falscher Key: Fehler, Key-Feld wird geleert
await page.fill("#oa-key", "falsch");
await page.click("button:has-text('Verbinden und Modelle laden')");
await page.waitForSelector("text=API-Key ungültig");
assert.equal(await page.inputValue("#oa-key"), "");
// richtiger Key: Modelle, filtern, wählen, übernehmen
await page.fill("#oa-key", "SYNTH-key");
await page.click("button:has-text('Verbinden und Modelle laden')");
await page.waitForSelector("#oa-model");
assert.equal(await page.locator("#oa-model option").count(), 3);
await page.fill("#oa-filter", "mini");
assert.equal(await page.locator("#oa-model option").count(), 1);
await page.fill("#oa-filter", "gpt");
await page.selectOption("#oa-model", "gpt-synth-2");
await page.screenshot({ path: `${out}/openai-modelle.png` });
await page.click("button:has-text('Übernehmen und verwenden')");
await page.waitForSelector("text=Wird verwendet: gpt-synth-2");
let calls = await page.evaluate(() => window.__CALLS);
assert.deepEqual(calls.find((c) => c[0] === "openai_connect" && c[1].key === "SYNTH-key")[1], { baseUrl: "https://api.openai.com/v1", key: "SYNTH-key", jsonObject: false });
assert.deepEqual(calls.find((c) => c[0] === "openai_apply")[1], { model: "gpt-synth-2" });
// Modellliste später neu laden, ohne Key neu einzugeben (nutzt den gespeicherten)
await page.click("#oa-refresh");
await page.waitForSelector("#oa-model");
calls = await page.evaluate(() => window.__CALLS);
assert.equal(calls.filter((c) => c[0] === "openai_connect").at(-1)[1].key, null);
// Der Key steht nirgends im Text der Seite
assert.ok(!(await page.textContent("body")).includes("SYNTH-key"));
// Anbieter wechseln: lokaler Server braucht keinen Key
await page.selectOption("#oa-preset", "lmstudio");
assert.equal(await page.isVisible("#oa-key"), false);
assert.match(await page.textContent(".setup"), /Lokaler Server: kein Key nötig/);
assert.equal(await page.inputValue("#oa-url"), "http://localhost:1234/v1");
await page.click("button:has-text('Verbinden und Modelle laden')");
await page.waitForSelector("#oa-model");
// anderer Cloud-Anbieter: gespeicherter Key wird nicht stillschweigend übernommen
await page.selectOption("#oa-preset", "openrouter");
assert.equal(await page.isVisible("#oa-key"), true);
assert.ok(!(await page.textContent(".setup")).includes("Ein Key ist gespeichert"));
// OmniRoute: läuft lokal, braucht aber einen Key und gilt als Cloud
await page.selectOption("#oa-preset", "omniroute");
assert.equal(await page.isVisible("#oa-key"), true);
assert.equal(await page.inputValue("#oa-url"), "http://localhost:20128/v1");
assert.match(await page.textContent(".setup"), /leitet deine Anfragen an Cloud-Anbieter weiter/);
assert.ok(!(await page.textContent(".setup")).includes("Lokaler Server: kein Key nötig"));
// Key löschen
await page.selectOption("#oa-preset", "openai");
await page.click("button:has-text('Gespeicherten Key löschen')");
await page.waitForSelector("#oa-preset");
calls = await page.evaluate(() => window.__CALLS);
assert.ok(calls.some((c) => c[0] === "openai_forget"));
await t.close();
assert.deepEqual(t.errors, []);
console.log("OpenAI-Panel ok");
