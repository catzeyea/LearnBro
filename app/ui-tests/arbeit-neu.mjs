// Arbeit aus dem Fach erzeugen und von einer zweiten KI gegenprüfen (#175). Mock-Daten, SYNTHETISCH.
import assert from "node:assert/strict";
import { start } from "./harness.mjs";

const out = process.argv[2] ?? "/tmp/shots";
const t = await start();
const page = await t.page({ height: 1000 });
await page.goto(`${t.base}/#fach/s1/ueben`);
await page.waitForSelector("#na-go");
// Zweite KI ist vorhanden: Gegenprüfung ist vorgewählt und nennt das Modell
assert.equal(await page.isChecked("#na-check"), true);
assert.match(await page.textContent("#na-check-hint"), /Claude/);
await page.fill("#na-topic", "Subnetting");
await page.fill("#na-count", "6");
await page.click("#na-go");
await page.waitForSelector("#na-play");
let calls = await page.evaluate(() => window.__CALLS);
const make = calls.find((c) => c[0] === "exam_make")[1];
assert.equal(make.kind, "topic");
assert.equal(make.value, "Subnetting");
assert.equal(make.count, 6);
assert.deepEqual(make.types, []);
// Die Gegenprüfung nutzt die andere KI und zeigt Übereinstimmung und Abweichung getrennt
assert.equal(calls.find((c) => c[0] === "exam_crosscheck")[1].ai, "claude");
await page.waitForSelector(".crosscheck");
const text = await page.textContent(".crosscheck");
assert.match(text, /1 von 3 stimmen überein, 1 weichen ab, 1 unklar/);
assert.match(text, /Cloud/);
assert.equal(await page.locator(".crosscheck .tag.warn").count(), 1);
assert.match(await page.textContent(".crosscheck .cmp"), /Musterlösung: 2 Byte/);
await page.screenshot({ path: `${out}/arbeit-neu.png`, fullPage: true });
// Abweichung melden
await page.click(".crosscheck >> text=Als fehlerhaft melden");
await page.waitForSelector("text=Als fehlerhaft gemeldet.");
calls = await page.evaluate(() => window.__CALLS);
assert.equal(calls.find((c) => c[0] === "exam_flag")[1].questionId, "q2");
// Ohne Haken keine Prüfung
await page.goto(`${t.base}/#fach/s1/ueben`);
await page.waitForSelector("#na-go");
await page.uncheck("#na-check");
await page.evaluate(() => { window.__CALLS.length = 0; });
await page.click("#na-go");
await page.waitForSelector("#na-play");
calls = await page.evaluate(() => window.__CALLS);
assert.equal(calls.some((c) => c[0] === "exam_crosscheck"), false);
// Bestehendes Blatt nachträglich gegenprüfen
await page.click(".check-btn");
await page.waitForSelector("ul.sheetlist .crosscheck");
// Ohne zweite KI: Haken aus und erklärt
const p2 = await t.page();
await p2.addInitScript(() => { window.__NO_PARTNER = true; });
await p2.goto(`${t.base}/#fach/s1/ueben`);
await p2.waitForSelector("#na-go");
assert.equal(await p2.isChecked("#na-check"), false);
assert.equal(await p2.isDisabled("#na-check"), true);
assert.match(await p2.textContent("#na-check-hint"), /keine zweite KI/);
await t.close();
assert.deepEqual(t.errors, []);
console.log("Arbeit erstellen und gegenprüfen ok");
