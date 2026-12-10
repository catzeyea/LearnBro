// Einstellungen: Bereiche (Tabs), Anbieter-Vergleich, KI pro Aufgabe, Verbrauch und Preise, Konten, Erklärungen.
import assert from "node:assert/strict";
import { start } from "./harness.mjs";

const out = process.argv[2] ?? "/tmp/shots";
const t = await start();
const page = await t.page({ handlers: "window.__MOODLE_IN = true;" });
await page.goto(`${t.base}/#einstellungen`);
await page.waitForSelector(".provgrid");
// Tabs
const tabs = await page.locator("[role=tab]").allTextContents();
assert.deepEqual(tabs, ["KI", "Fächer & Datenschutz", "Lernen", "Daten & Konten"]);
assert.equal(await page.getAttribute("#tab-ki", "aria-selected"), "true");
// Anbieter-Vergleich: vier Karten mit Eigenschaften, einer aktiv
assert.equal(await page.locator(".prov").count(), 4);
const first = await page.textContent(".prov[data-provider=ollama]");
assert.match(first, /kostenlos/);
assert.match(first, /Grafikkarte/);
assert.match(await page.textContent(".prov[data-provider=claude-code]"), /Claude-Abo nötig/);
assert.match(await page.textContent(".prov[data-provider=claude-code]"), /Noch nicht eingerichtet/);
assert.equal(await page.locator(".prov.active").count(), 1);
await page.click("summary:has-text('Welche passt zu mir?')");
assert.match(await page.textContent("details.more"), /Keine starke Grafikkarte, kein Abo/);
await page.screenshot({ path: `${out}/einstellungen-ki.png`, fullPage: true });
// nicht eingerichteter Anbieter: „Einrichten“ zeigt sein Panel, ohne den Standard zu ändern
await page.click(".prov[data-provider=claude-code] button:has-text('Einrichten')");
await page.waitForSelector("h3:has-text('Claude über dein Abo')");
assert.equal(await page.locator(".prov.active[data-provider=ollama]").count(), 1);
// eingerichteter Anbieter: als Standard verwenden
await page.click(".prov[data-provider=claude] button:has-text('Als Standard verwenden')");
await page.waitForSelector(".prov.active[data-provider=claude]");
// KI pro Aufgabe
assert.equal(await page.locator("section:has(h2:has-text('KI pro Aufgabe')) select").count(), 4);
await page.selectOption("#task-critic", "ollama");
await page.waitForFunction(() => window.__CALLS.some((c) => c[0] === "ai_set_task"));
let calls = await page.evaluate(() => window.__CALLS);
assert.deepEqual(calls.find((c) => c[0] === "ai_set_task")[1], { purpose: "critic", provider: "ollama" });
// Verbrauch: lokale Zeile ohne Kosten, Cloud-Zeile ohne Preis → Preis eintragen
await page.waitForSelector("table.usage");
let usage = await page.textContent("table.usage");
assert.match(usage, /keine \(lokal\)/);
assert.match(usage, /kein Preis hinterlegt/);
await page.fill("input[aria-label='Eingabepreis claude-test']", "3");
await page.fill("input[aria-label='Ausgabepreis claude-test']", "15");
await page.click("button:has-text('Speichern') >> nth=-1");
await page.waitForSelector("text=Summe geschätzt: 0,1050 EUR");
calls = await page.evaluate(() => window.__CALLS);
assert.deepEqual(calls.find((c) => c[0] === "ai_price_set")[1], { model: "claude-test", input: 3, output: 15, currency: "EUR" });
await page.selectOption("#usage-period", "all");
await page.waitForFunction(() => window.__CALLS.some((c) => c[0] === "ai_usage" && c[1].month === false));
await page.screenshot({ path: `${out}/einstellungen-verbrauch.png`, fullPage: true });
// Erklär-Knopf
await page.click("button[aria-label='Was sind Token?']");
assert.match(await page.textContent(".helptext >> visible=true"), /Einheit, in der KI-Anbieter abrechnen/);
// Datenschutz
await page.click("role=tab[name='Fächer & Datenschutz']");
assert.equal(await page.getAttribute("#tab-privacy", "aria-selected"), "true");
await page.waitForSelector("text=LF7 (Testdaten): Cloud-KI erlauben");
// Daten & Konten: Moodle abmelden, Keys einzeln löschen
await page.click("role=tab[name='Daten & Konten']");
await page.waitForSelector("text=angemeldet als alek");
assert.match(await page.textContent(".tabbody"), /Claude API-Key/);
await page.screenshot({ path: `${out}/einstellungen-konten.png`, fullPage: true });
await page.click("button:has-text('Abmelden')");
await page.waitForFunction(() => window.__CALLS.some((c) => c[0] === "moodle_logout"));
// Tastatur: Pfeil rechts wechselt den Tab
await page.focus("#tab-daten");
await page.keyboard.press("ArrowLeft");
await page.waitForSelector("#tab-lernen[aria-selected=true]");
await t.close();
assert.deepEqual(t.errors, []);
console.log("Einstellungen ok");
