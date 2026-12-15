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
// #142: KI-Label, Neu erzeugen mit anderer KI, alter bleibt bis zur Bestätigung
assert.match(await page.textContent("article.sheet"), /Lokal · Ollama \(gpt-oss:20b\)/);
await page.click(".regen-btn");
await page.click(".regen-go");
await page.waitForSelector(".discard-old");
assert.match(await page.textContent(".regen"), /Der alte \(Ollama \(gpt-oss:20b\)\) ist noch da/);
await page.click("text=Neuen ansehen");
await page.waitForSelector("article.sheet:has-text('Cloud · Claude')");
await page.screenshot({ path: `${out}/lernzettel-neu-erzeugen.png` });
const regen = await page.evaluate(() => window.__CALLS.find((c) => c[0] === "sheet_regenerate")[1]);
assert.equal(regen.id, "h1");
assert.ok(!(await page.evaluate(() => window.__CALLS.some((c) => c[0] === "sheet_discard"))), "nichts gelöscht ohne Bestätigung");
await t.close();
assert.deepEqual(t.errors, []);
console.log("Lernzettel-Ablauf ok");
