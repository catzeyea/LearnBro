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
await page.click("button:has-text('Weiter')");
await page.fill("textarea", "Das Lastenheft ist vom Kunden.");
await page.click("button:has-text('Abgeben')");
await page.waitForSelector("text=Auswertung");
await page.waitForSelector("text=4 von 8 Punkten");
await page.click("button:has-text('richtig (4)')");
await page.waitForSelector("text=8 von 8 Punkten");
assert.ok(!(await page.locator("main").innerText()).includes("false"), "kein Text 'false' in der Oberfläche");
await page.screenshot({ path: `${out}/pruefung-ergebnis.png`, fullPage: true });
const calls = await page.evaluate(() => window.__CALLS.filter((c) => c[0] === "exam_solution").map((c) => c[1]));
assert.deepEqual(calls[0], { questionId: "q1", answer: "b" });
await t.close();
assert.deepEqual(t.errors, []);
console.log("Prüfung-Ablauf ok");
