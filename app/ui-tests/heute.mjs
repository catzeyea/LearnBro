// Startseite: Schwachstellen-Liste mit Lernzettel-Knopf, KI-Hinweis.
import assert from "node:assert/strict";
import { start } from "./harness.mjs";

const out = process.argv[2] ?? "/tmp/shots";
const t = await start();
const page = await t.page({ handlers: `window.__HANDLERS = { ai_status: () => ({ providers: [], ready: false, problem: "kein Modell gewählt", model: null, local: null, embedder_ready: false, subjects: [], data_dir: "/x" }) };` });
await page.goto(`${t.base}/#heute`);
await page.waitForSelector("text=Hier hakt es noch");
await page.waitForSelector("section[aria-label='Erste Schritte'] >> text=KI einrichten");
await page.screenshot({ path: `${out}/heute-schwach.png`, fullPage: true });
await page.click("text=Lernzettel dazu");
await page.waitForSelector("text=Erledigt");
const calls = await page.evaluate(() => window.__CALLS);
assert.deepEqual(calls.find((c) => c[0] === "make_sheet")[1],
  { subjectId: "s1", kind: "item", value: "i1", style: "cheatsheet", length: "short" });
await t.close();
assert.deepEqual(t.errors, []);
console.log("Heute-Ablauf ok");
