// Arbeiten: Leerzustand, anlegen mit Datum und Themen, Countdown, Reihenfolge nach Datum, Filter, bearbeiten, löschen.
import assert from "node:assert/strict";
import { start } from "./harness.mjs";

const out = process.argv[2] ?? "/tmp/shots";
const t = await start();
const page = await t.page();
await page.goto(`${t.base}/#arbeiten`);
await page.waitForSelector("text=Noch keine Arbeit");
await page.screenshot({ path: `${out}/arbeiten-leer.png` });
// Titel fehlt → verständliche Meldung
await page.click("#anew");
await page.click("#asave");
await page.waitForSelector("text=Bitte einen Titel eingeben");
// Anlegen
await page.fill("#a-title", "Klassenarbeit 2");
await page.fill("#a-date", "2026-12-19");
await page.fill("#a-topics", "Netzwerke, TCP\nOSI-Modell");
await page.fill("#a-notes", "Taschenrechner erlaubt");
await page.click("#asave");
await page.waitForSelector(".arbeit:has-text('Klassenarbeit 2')");
assert.match(await page.textContent(".arbeit"), /in 7 Tagen/);
assert.equal(await page.locator(".arbeit .chip").count(), 3);
// Zweite Arbeit mit früherem Datum steht oben, eine ohne Datum zuletzt
await page.click("#anew");
await page.fill("#a-title", "Test Mathe");
await page.selectOption("#a-kind", "test");
await page.selectOption("#a-subj", "s2");
await page.fill("#a-date", "2026-12-14");
await page.click("#asave");
await page.click("#anew");
await page.fill("#a-title", "Irgendwann");
await page.click("#asave");
await page.waitForSelector(".arbeit:has-text('Irgendwann')");
const titles = await page.locator(".arbeit h2").allTextContents();
assert.deepEqual(titles, ["Test Mathe", "Klassenarbeit 2", "Irgendwann"]);
await page.screenshot({ path: `${out}/arbeiten-liste.png`, fullPage: true });
// Filter nach Fach
await page.selectOption("#af", "s2");
await page.waitForFunction(() => document.querySelectorAll(".arbeit").length === 1);
await page.selectOption("#af", "");
// Bearbeiten und Löschen mit Bestätigung
await page.click(".arbeit:has-text('Klassenarbeit 2') button:has-text('Bearbeiten')");
await page.fill("#a-title", "Klassenarbeit 2b");
await page.click("#asave");
await page.waitForSelector(".arbeit:has-text('Klassenarbeit 2b')");
await page.click(".arbeit:has-text('Irgendwann') button:has-text('Löschen')");
await page.click("#adel");
await page.waitForFunction(() => document.querySelectorAll(".arbeit").length === 2);
const calls = await page.evaluate(() => window.__CALLS.filter((c) => c[0] === "assessment_create").map((c) => c[1].input));
const k2 = calls.find((c) => c.title === "Klassenarbeit 2");
assert.deepEqual(k2.topics, ["Netzwerke", "TCP", "OSI-Modell"]);
assert.equal(k2.due_date, "2026-12-19");
// #130: Themen abhaken, Lernplan, Erzeugen mit vorbelegtem Thema, Ergebnis eintragen
await page.click(".arbeit:has-text('Klassenarbeit 2b') .chip:has-text('TCP') input");
await page.waitForSelector(".arbeit:has-text('Klassenarbeit 2b'):has-text('1 von 3 Themen erledigt')");
await page.click(".arbeit:has-text('Klassenarbeit 2b') .plan-btn");
await page.waitForSelector(".plan .planlist li");
const planText = await page.textContent(".plan");
assert.match(planText, /Heute: Netzwerke/);
assert.ok(!planText.includes("TCP"), "abgehaktes Thema steht nicht im Plan");
assert.match(planText, /Schätzung/);
await page.click(".arbeit:has-text('Klassenarbeit 2b') .gen-btn");
await page.click(".gen-cards");
await page.waitForSelector("#gen-topic");
assert.equal(await page.inputValue("#gen-topic"), "Netzwerke");
assert.equal(await page.inputValue("#gen-mode"), "topic");
await page.click(".arbeit:has-text('Klassenarbeit 2b') .res-btn");
await page.fill("#r-grade", "2");
await page.fill("#r-notes", "OSI war schwer");
await page.click("#r-save");
await page.waitForSelector("[data-grade]:has-text('Ergebnis: 2 · OSI war schwer')");
await t.close();
assert.deepEqual(t.errors, []);
console.log("Arbeiten ok");
