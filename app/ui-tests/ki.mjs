// Fach-Chat und Einstellungen durchklicken.
import assert from "node:assert/strict";
import { start } from "./harness.mjs";

const out = process.argv[2] ?? "/tmp/shots";
const t = await start();
const page = await t.page();
await page.goto(`${t.base}/#fragen`);
await page.waitForSelector("textarea");
await page.fill("textarea", "Was ist ein Lastenheft?");
await page.keyboard.press("Enter");
await page.waitForSelector(".sources");
await page.screenshot({ path: `${out}/fragen.png` });
const calls = await page.evaluate(() => window.__CALLS);
const asked = calls.find((c) => c[0] === "chat_ask")[1];
assert.equal(asked.subjectId, "s1");
assert.equal(asked.question, "Was ist ein Lastenheft?");
await page.goto(`${t.base}/#einstellungen`);
await page.waitForSelector(".provgrid");
await page.screenshot({ path: `${out}/einstellungen.png` });
await page.click("button:has-text('Standard-KI testen')");
await page.waitForSelector("text=Antwort: Ollama");
await page.click("role=tab[name='Datenschutz']");
await page.check("input[aria-label='LF7 (Testdaten): Cloud-KI erlauben']");
await page.waitForSelector("text=Cloud-KI erlaubt.");
await t.close();
assert.deepEqual(t.errors, []);
console.log("KI-Ablauf ok");
