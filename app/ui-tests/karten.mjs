import assert from "node:assert/strict";
import { start } from "./harness.mjs";

const out = process.argv[2] ?? "/tmp/shots";
const t = await start();
const page = await t.page();
await page.goto(`${t.base}/#lernen`);
await page.waitForSelector("summary:has-text('Alle Karten ansehen')");
await page.click("summary:has-text('Alle Karten ansehen')");
await page.waitForSelector("text=als fehlerhaft gemeldet");
await page.screenshot({ path: `${out}/karten.png`, fullPage: true });
await page.click("button:has-text('Wieder aufnehmen')");
await page.waitForSelector("text=Karte ist wieder dabei.");
const calls = await page.evaluate(() => window.__CALLS);
assert.deepEqual(calls.find((c) => c[0] === "cards_restore")[1], { cardId: "c2" });
await t.close();
assert.deepEqual(t.errors, []);
console.log("Karten-Ablauf ok");
