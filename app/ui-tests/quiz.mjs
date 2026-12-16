// Quiz pro Fach (#176): erzeugen, Frage für Frage mit Auflösung und Quelle, Auswertung, Falsche zu Karten. Mock-Daten, SYNTHETISCH.
import assert from "node:assert/strict";
import { start } from "./harness.mjs";

const out = process.argv[2] ?? "/tmp/shots";
const t = await start();
const page = await t.page({ height: 900 });
await page.goto(`${t.base}/#fach/s1/uebersicht`);
await page.waitForSelector("#qz-go");
await page.fill("#qz-topic", "Subnetting");
await page.selectOption("#qz-count", "5");
await page.click("#qz-go");
await page.waitForSelector(".quiz-choice");
let calls = await page.evaluate(() => window.__CALLS);
const make = calls.find((c) => c[0] === "exam_make")[1];
assert.deepEqual(make.types, ["mc"]);
assert.equal(make.count, 5);
assert.equal(make.minutes, null);
assert.equal(make.title, "Quiz: Subnetting");
assert.match(await page.textContent(".quiz"), /Frage 1 von 2/);
// Frage 1 richtig beantworten (b = OPC UA)
await page.click('.quiz-choice[data-letter="b"]');
await page.waitForSelector("text=Richtig.");
assert.equal(await page.locator(".quiz-choice.right").count(), 1);
assert.match(await page.textContent(".quiz-feedback"), /Skript\.pdf, S\. 3/);
assert.equal(await page.locator(".quiz-choice:not([disabled])").count(), 0, "nach der Antwort gesperrt");
await page.click("#qz-next");
// Frage 2 falsch (b statt a): richtige Antwort wird gezeigt
await page.click('.quiz-choice[data-letter="b"]');
await page.waitForSelector("text=Leider falsch.");
assert.match(await page.textContent(".quiz-feedback"), /Richtig ist: a\) 62/);
assert.equal(await page.locator(".quiz-choice.right").count(), 1);
assert.equal(await page.locator(".quiz-choice.wrong").count(), 1);
await page.screenshot({ path: `${out}/quiz-antwort.png` });
await page.click("#qz-next");
await page.waitForSelector("text=1 von 2 richtig");
calls = await page.evaluate(() => window.__CALLS);
const saved = calls.find((c) => c[0] === "exam_save_result")[1];
assert.deepEqual(saved.answers.map((a) => [a.question_id, a.answer, a.points]), [["q1", "b", 4], ["q3", "b", 0]]);
await page.waitForSelector("text=Ergebnis gespeichert");
await page.click("#qz-cards");
await page.waitForSelector("text=1 Karte angelegt");
assert.deepEqual(calls.length > 0 && (await page.evaluate(() => window.__CALLS)).find((c) => c[0] === "exam_to_cards")[1].questionIds, ["q3"]);
await page.screenshot({ path: `${out}/quiz-ende.png` });
// Beenden mittendrin führt zurück zur Eingabe
await page.click("#qz-again");
await page.waitForSelector(".quiz-choice");
await page.click("#qz-stop");
await page.waitForSelector("#qz-go");
await t.close();
assert.deepEqual(t.errors, []);
console.log("Quiz ok");
