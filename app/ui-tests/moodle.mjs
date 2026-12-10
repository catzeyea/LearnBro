// Moodle: falsche Anmeldung zeigt Fehler, richtige zeigt Kurse, Import läuft.
import assert from "node:assert/strict";
import { start } from "./harness.mjs";

const out = process.argv[2] ?? "/tmp/shots";
const t = await start();
const page = await t.page();
await page.goto(`${t.base}/#material`);
await page.waitForSelector("#muser");
await page.screenshot({ path: `${out}/moodle-login.png`, fullPage: true });
await page.fill("#muser", "alek");
await page.fill("#mpw", "falsch");
await page.click("button:has-text('Anmelden')");
await page.waitForSelector("text=Anmeldung abgelehnt");
assert.equal(await page.inputValue("#mpw"), "", "Passwort-Feld wird nach dem Versuch geleert");
await page.fill("#mpw", "richtig");
await page.press("#mpw", "Enter");
await page.waitForSelector("text=Lernfeld 7 Netzwerke");
await page.screenshot({ path: `${out}/moodle-kurse.png`, fullPage: true });
await page.click("li.course >> nth=0 >> button");
await page.waitForSelector("text=Fertig");
const calls = await page.evaluate(() => window.__CALLS);
assert.deepEqual(calls.find((c) => c[0] === "moodle_import")[1], { courseId: 4052, subject: "LF7" });
await t.close();
assert.deepEqual(t.errors, []);
console.log("Moodle-Ablauf ok");
