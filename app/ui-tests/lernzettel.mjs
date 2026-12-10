import assert from "node:assert/strict";
import { start } from "./harness.mjs";

const out = process.argv[2] ?? "/tmp/shots";
const t = await start();
const page = await t.page();
await page.goto(`${t.base}/#lernzettel`);
await page.waitForSelector("article.sheet");
await page.screenshot({ path: `${out}/lernzettel.png` });
assert.ok(await page.locator("text=Quelle: LA1 Blind-Doku.pdf, S. 3").count());
await page.click("text=Als Webseite speichern");
await page.waitForSelector("text=Gespeichert");
await t.close();
assert.deepEqual(t.errors, []);
console.log("Lernzettel-Ablauf ok");
