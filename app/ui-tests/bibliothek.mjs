// Material-Übersicht: Status, Textvorschau, Abgleich mit Moodle.
import assert from "node:assert/strict";
import { start } from "./harness.mjs";

const out = process.argv[2] ?? "/tmp/shots";
const t = await start();
const page = await t.page();
await page.goto(`${t.base}/#material`);
await page.waitForSelector("text=Was LearnBro gelesen hat");
await page.waitForSelector("text=Skript.pdf");
await page.click("button.link:has-text('Skript.pdf')");
await page.waitForSelector("text=Ein Lastenheft beschreibt");
await page.click("text=Auf neue Moodle-Dateien prüfen");
await page.waitForSelector("text=Jetzt übernehmen");
await page.screenshot({ path: `${out}/bibliothek.png`, fullPage: true });
await page.click("text=Jetzt übernehmen");
await page.waitForSelector("text=Fertig");
const calls = await page.evaluate(() => window.__CALLS.map((c) => c[0]));
assert.ok(calls.includes("moodle_update"));
await t.close();
assert.deepEqual(t.errors, []);
console.log("Bibliothek-Ablauf ok");
