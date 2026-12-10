import assert from "node:assert/strict";
import { start } from "./harness.mjs";

const out = process.argv[2] ?? "/tmp/shots";
const t = await start();
const page = await t.page();
await page.goto(`${t.base}/#heute`);
await page.waitForSelector("text=5 von 20 Karten");
await page.screenshot({ path: `${out}/tagesziel.png` });
await page.goto(`${t.base}/#einstellungen`);
await page.waitForSelector("#goal");
await page.fill("#goal", "5");
await page.press("#goal", "Tab");
await page.waitForSelector("text=Tagesziel: 5 Karten.");
await page.goto(`${t.base}/#heute`);
await page.waitForSelector("text=Tagesziel geschafft");
await t.close();
assert.deepEqual(t.errors, []);
console.log("Tagesziel-Ablauf ok");
