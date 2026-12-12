// Prüfung üben: Fach, starten, MC + Freitext beantworten, abgeben, selbst bewerten.
import assert from "node:assert/strict";
import { start } from "./harness.mjs";

const out = process.argv[2] ?? "/tmp/shots";
const t = await start();
const page = await t.page();
await page.goto(`${t.base}/#pruefung`);
await page.click("text=Übungsblatt Netzwerke");
await page.waitForSelector("text=Prüfung starten");
await page.screenshot({ path: `${out}/pruefung-intro.png` });
await page.click("text=Prüfung starten");
await page.waitForSelector("text=Welcher Standard");
await page.check("text=b) OPC UA");
await page.screenshot({ path: `${out}/pruefung-frage.png` });
// Pause blendet die Aufgabe aus, Weitermachen holt sie zurück
await page.click("#pause");
await page.waitForSelector("#pausecard");
await page.click("#pausecard button");
await page.waitForSelector("text=Welcher Standard");
// Markieren und Aufgabenübersicht
await page.check("#mark");
assert.match(await page.getAttribute(".taskmap button >> nth=0", "aria-label"), /markiert/);
// Abbrechen braucht Bestätigung, „Weiter üben“ bleibt in der Prüfung
await page.click("#cancel");
await page.click("#cancel-no");
await page.waitForSelector("text=Welcher Standard");
await page.click("button:has-text('Weiter')");
await page.fill("textarea", "Das Lastenheft ist vom Kunden.");
await page.click("button:has-text('Abgeben')");
await page.waitForSelector("text=Auswertung");
await page.waitForSelector("text=4 von 8 Punkten");
await page.click("button:has-text('richtig (4)')");
await page.waitForSelector("text=8 von 8 Punkten");
assert.ok(!(await page.locator("main").innerText()).includes("false"), "kein Text 'false' in der Oberfläche");
await page.screenshot({ path: `${out}/pruefung-ergebnis.png`, fullPage: true });
await page.click("#tocards");
await page.waitForSelector("#savestate:has-text('Keine falschen')");
await page.click("button:has-text('falsch (0)')");
await page.waitForSelector("text=4 von 8 Punkten");
await page.click("#tocards");
await page.waitForSelector("#savestate:has-text('Karte angelegt')");
await page.click(".result-q >> nth=0 >> button:has-text('fehlerhaft')");
await page.click("#save");
await page.waitForSelector("#savestate:has-text('Gespeichert')");
const saved = await page.evaluate(() => window.__SAVED);
assert.equal(saved.examId, "e1");
assert.equal(saved.answers.length, 2);
await page.click("text=Zur Übersicht");
await page.waitForSelector("#history table");
// Abbrechen mit Bestätigung führt zurück zur Liste
await page.click("text=Übungsblatt Netzwerke");
await page.click("text=Prüfung starten");
await page.click("#cancel");
await page.click("#cancel-yes");
await page.waitForSelector("text=Bisherige Versuche");
const calls = await page.evaluate(() => window.__CALLS.filter((c) => c[0] === "exam_solution").map((c) => c[1]));
assert.deepEqual(calls[0], { questionId: "q1", answer: "b" });
await t.close();
assert.deepEqual(t.errors, []);
console.log("Prüfung-Ablauf ok");
