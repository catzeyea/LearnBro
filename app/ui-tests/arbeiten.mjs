// Arbeiten: Leerzustand, Assistent in 3 Schritten (Tags, Vorschläge, Themenzettel, Entwurf), Countdown, Reihenfolge nach Datum, Filter, bearbeiten, löschen.
import assert from "node:assert/strict";
import { start } from "./harness.mjs";

const out = process.argv[2] ?? "/tmp/shots";
const t = await start();
const page = await t.page();
await page.goto(`${t.base}/#arbeiten`);
await page.waitForSelector("text=Noch keine Arbeit");
await page.screenshot({ path: `${out}/arbeiten-leer.png` });
const stored = () => page.evaluate(() => window.__ASM ?? []);
const gone = () => page.waitForSelector("#a-title", { state: "detached" });

// Titel fehlt → verständliche Meldung
await page.click("#anew");
await page.fill("#a-title", "");
await page.click("#anext");
await page.waitForSelector("text=Bitte einen Titel eingeben");
// Schritt 1, Enter führt weiter
await page.fill("#a-title", "Klassenarbeit 2");
await page.fill("#a-date", "2026-12-19");
await page.press("#a-title", "Enter");
// Schritt 2: Tags per Enter, Vorschlag per Klick, Themenzettel
await page.fill("#a-topic", "Netzwerke");
await page.press("#a-topic", "Enter");
await page.fill("#a-topic", "TCP, OSI-Modell");
await page.press("#a-topic", "Enter");
await page.click("button:has-text('+ Subnetting')");
await page.fill("#a-notes", "Taschenrechner erlaubt");
await page.click("#a-import");
await page.click("button:has-text('+ VLAN')");
assert.match(await page.inputValue("#a-notes"), /Taschenrechner erlaubt\n\nThemen für die Arbeit/);
await page.click("button[aria-label='Thema TCP entfernen']");
// Entwurf wird von selbst gespeichert, ohne Doppelte
await page.waitForFunction(() => window.__ASM?.[0]?.topics.includes("VLAN") && !window.__ASM[0].topics.includes("TCP"));
assert.equal((await stored()).length, 1);
assert.equal((await stored())[0].status, "entwurf");
await page.screenshot({ path: `${out}/arbeiten-themen.png`, fullPage: true });
// Schritt 3
await page.click("#anext");
await page.waitForSelector("#a-summary:has-text('Taschenrechner erlaubt')");
await page.click("#asave");
await gone();
const [k2] = await stored();
assert.deepEqual(k2.topics, ["Netzwerke", "OSI-Modell", "Subnetting", "VLAN"]);
assert.equal(k2.due_date, "2026-12-19");
assert.equal(k2.status, "geplant");
assert.match(await page.textContent(".arbeit"), /in 7 Tagen/);
assert.equal(await page.locator(".arbeit .chip").count(), 4);

// Zweite Arbeit mit früherem Datum steht oben, eine ohne Datum zuletzt
await page.click("#anew");
await page.fill("#a-title", "Test Mathe");
await page.selectOption("#a-kind", "test");
await page.selectOption("#a-subj", "s2");
await page.fill("#a-date", "2026-12-14");
await page.click("#aclose");
await gone();
await page.click("#anew");
await page.fill("#a-title", "Irgendwann");
// Seitenwechsel speichert den Entwurf noch
await page.evaluate(() => (location.hash = "#heute"));
await page.waitForFunction(() => window.__ASM.length === 3);
await page.evaluate(() => (location.hash = "#arbeiten"));
await page.waitForSelector(".arbeit:has-text('Irgendwann')");
const titles = await page.locator(".arbeit h2").allTextContents();
assert.deepEqual(titles, ["Test Mathe", "Klassenarbeit 2", "Irgendwann"]);
await page.screenshot({ path: `${out}/arbeiten-liste.png`, fullPage: true });
// Filter nach Fach
await page.selectOption("#af", "s2");
await page.waitForFunction(() => document.querySelectorAll(".arbeit").length === 1);
await page.selectOption("#af", "");
// Bearbeiten (Status bleibt) und Löschen mit Bestätigung
await page.click(".arbeit:has-text('Klassenarbeit 2') button:has-text('Bearbeiten')");
await page.fill("#a-title", "Klassenarbeit 2b");
await page.press("#a-title", "Escape");
await gone();
await page.waitForSelector(".arbeit:has-text('Klassenarbeit 2b')");
assert.equal((await stored()).find((a) => a.title === "Klassenarbeit 2b").status, "geplant");
await page.click(".arbeit:has-text('Irgendwann') button:has-text('Löschen')");
await page.click("#adel");
await page.waitForFunction(() => document.querySelectorAll(".arbeit").length === 2);
await t.close();
assert.deepEqual(t.errors, []);
console.log("Arbeiten ok");
