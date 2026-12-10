// Material-Import durchklicken: wählen, Vorschau, importieren, Ergebnis.
import assert from "node:assert/strict";
import { start } from "./harness.mjs";

const out = process.argv[2] ?? "/tmp/shots";
const t = await start();
const page = await t.page();
await page.goto(`${t.base}/#material`);
await page.waitForSelector(".dropzone");
await page.screenshot({ path: `${out}/material-start.png` });
await page.click("text=Ordner wählen");
await page.waitForSelector("text=Vorschau");
await page.selectOption("#subject", "Wirtschaft (Testdaten)");
await page.screenshot({ path: `${out}/material-vorschau.png` });
await page.click("text=2 Dateien importieren");
await page.waitForSelector("text=Fertig");
await page.screenshot({ path: `${out}/material-ergebnis.png` });
const calls = await page.evaluate(() => window.__CALLS);
assert.deepEqual(calls.find((c) => c[0] === "import_run")[1],
  { path: "/home/test/Berufsschule/LF7", subject: "Wirtschaft (Testdaten)", exam: false });
await t.close();
assert.deepEqual(t.errors, []);
console.log("Material-Ablauf ok");
