// Erste Schritte: Startliste mit Hardwarefrage, Rundgang, Hilfeseite. Alle Daten sind synthetisch.
import assert from "node:assert/strict";
import { start } from "./harness.mjs";

const out = process.argv[2] ?? "/tmp/shots";
const t = await start();
const home = (extra = "") => `window.__HANDLERS = { ai_status: () => ({ ready: false, providers: [{ id: "ollama", active: true, ready: false }, { id: "claude-code" }, { id: "claude" }, { id: "openai" }], purposes: [] }), home: () => ({ subjects: [{ id: "s1", name: "LF7 (Testdaten)", items: 3, chunks: 50, cards: 4, due: 0, sheets: 0 }], today: 0, streak_days: 0, next_action: "done", next_count: 0 }), ${extra} };`;
const page = await t.page({ handlers: home() });
await page.goto(`${t.base}/#heute`);
await page.waitForSelector("section[aria-label='Erste Schritte']");
await page.screenshot({ path: `${out}/erste-schritte.png` });
// Hardwarefrage führt zum passenden Anbieter
await page.click("#hw-no");
await page.waitForSelector("h1:has-text('Einstellungen')");
assert.match(await page.textContent(".setup, section.card h2 >> nth=0").catch(() => ""), /./);
assert.ok(await page.locator("text=Claude über dein Abo").count() > 0);
// Ausblenden bleibt erhalten, Hilfe holt die Liste zurück
await page.goto(`${t.base}/#heute`);
await page.click("button:has-text('Ausblenden')");
assert.equal(await page.locator("section[aria-label='Erste Schritte']").count(), 0);
await page.goto(`${t.base}/#hilfe`);
await page.waitForSelector("details.faq");
assert.ok((await page.locator("details.faq").count()) >= 5);
await page.click("#start-again");
await page.waitForSelector("section[aria-label='Erste Schritte']");
// Rundgang: Weiter, Zurück, Esc
await page.click("button:has-text('Rundgang starten')");
await page.waitForSelector("#tour");
assert.match(await page.textContent("#tour"), /Schritt 1 von 7/);
assert.equal(await page.locator("#nav-heute.tour-on").count(), 1);
await page.keyboard.press("Enter");
assert.match(await page.textContent("#tour"), /Schritt 2 von 7/);
await page.click("#tour-back");
assert.match(await page.textContent("#tour"), /Schritt 1 von 7/);
await page.screenshot({ path: `${out}/rundgang.png` });
await page.keyboard.press("Escape");
assert.equal(await page.locator("#tour").count(), 0);
assert.equal(await page.locator("#navlist a.tour-on").count(), 0);
assert.deepEqual(t.errors, []);
await t.close();
console.log("ok ersteinrichtung");
