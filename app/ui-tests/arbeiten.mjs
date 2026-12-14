// Arbeiten: Leerzustand, Assistent in 3 Schritten (Tags, Vorschläge, Themenzettel, Tastatur, Entwurf),
// Countdown, Reihenfolge nach Datum, Filter, bearbeiten, löschen.
import assert from "node:assert/strict";
import { start } from "./harness.mjs";

const out = process.argv[2] ?? "/tmp/shots";
const t = await start();
const page = await t.page();
const stored = () => page.evaluate(() => window.__ASM ?? []);
const step = (n) => page.waitForSelector(`#a-step:has-text('Schritt ${n} von 3')`);
await page.goto(`${t.base}/#arbeiten`);
await page.waitForSelector("text=Noch keine Arbeit");
await page.screenshot({ path: `${out}/arbeiten-leer.png` });
// Titel fehlt → verständliche Meldung
await page.click("#anew");
await page.click("#anext");
await page.waitForSelector("text=Bitte einen Titel eingeben");
// Schritt 1, weiter mit Enter
await page.fill("#a-title", "Klassenarbeit 2");
await page.fill("#a-date", "2026-12-19");
await page.press("#a-title", "Enter");
await step(2);
assert.equal((await stored())[0].status, "entwurf");
// Schritt 2: Tags mit Enter, Vorschlag per Klick, Themenzettel
await page.fill("#a-topic", "Netzwerke");
await page.press("#a-topic", "Enter");
await page.fill("#a-topic", "TCP");
await page.press("#a-topic", "Enter");
await step(2);
await page.click("#a-suggest button:has-text('OSI-Modell')");
assert.equal(await page.locator("#a-tags .chip").count(), 3);
await page.fill("#a-notes", "Taschenrechner erlaubt");
await page.click("#a-sheet");
await page.waitForFunction(() => document.querySelector("#a-notes").value.includes("Routing und VLAN"));
// Automatisch gespeichert, ohne Knopfdruck
await page.waitForFunction(() => window.__ASM[0].topics.length === 3 && window.__ASM[0].notes.includes("VLAN"));
await page.screenshot({ path: `${out}/arbeiten-themen.png`, fullPage: true });
await page.click("#anext");
await step(3);
assert.match(await page.textContent(".summary"), /Netzwerke.*TCP.*OSI-Modell/);
await page.click("#asave");
await page.waitForSelector(".arbeit:has-text('Klassenarbeit 2')");
assert.match(await page.textContent(".arbeit"), /in 7 Tagen/);
assert.equal(await page.locator(".arbeit .chip").count(), 3);
assert.equal((await stored())[0].status, "geplant");

// Weitere Arbeiten nur als Entwurf; früheres Datum steht oben, ohne Datum zuletzt
await page.click("#anew");
await page.fill("#a-title", "Test Mathe");
await page.selectOption("#a-kind", "test");
await page.selectOption("#a-subj", "s2");
await page.fill("#a-date", "2026-12-14");
await page.click("#aclose");
await page.waitForSelector(".arbeit:has-text('Test Mathe')");
await page.click("#anew");
await page.fill("#a-title", "Irgendwann");
// Verlassen der Seite speichert den Entwurf
await page.click("#nav-heute");
await page.click("#nav-arbeiten");
await page.waitForSelector(".arbeit:has-text('Irgendwann')");
const titles = await page.locator(".arbeit h2").allTextContents();
assert.deepEqual(titles, ["Test Mathe", "Klassenarbeit 2", "Irgendwann"]);
await page.screenshot({ path: `${out}/arbeiten-liste.png`, fullPage: true });
// Filter nach Fach
await page.selectOption("#af", "s2");
await page.waitForFunction(() => document.querySelectorAll(".arbeit").length === 1);
await page.selectOption("#af", "");
// Später bearbeiten, ohne einen Entwurf doppelt anzulegen
await page.click(".arbeit:has-text('Klassenarbeit 2') button:has-text('Bearbeiten')");
await page.fill("#a-title", "Klassenarbeit 2b");
await page.click("#aclose");
await page.waitForSelector(".arbeit:has-text('Klassenarbeit 2b')");
assert.equal((await stored()).length, 3);
await page.click(".arbeit:has-text('Irgendwann') button:has-text('Löschen')");
await page.click("#adel");
await page.waitForFunction(() => document.querySelectorAll(".arbeit").length === 2);
await t.close();
assert.deepEqual(t.errors, []);
console.log("Arbeiten ok");
