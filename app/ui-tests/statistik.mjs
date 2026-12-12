// Lernstatistik: Wochenbalken mit Tabelle, Serie dezent und abschaltbar, Lernzeit wird nach der Sitzung gespeichert.
import assert from "node:assert/strict";
import { start } from "./harness.mjs";

const out = process.argv[2] ?? "/tmp/shots";
const t = await start();
const page = await t.page();
await page.goto(`${t.base}/#heute`);
await page.waitForSelector("#stats");
assert.equal(await page.locator("#stats .wcol").count(), 7);
assert.match(await page.getAttribute("#stats .weekbars", "aria-label"), /Karten pro Tag/);
const text = await page.textContent("#stats");
assert.match(text, /62 Karten gelernt, 1 h 15 min Lernzeit/); // 5+0+12+8+20+3+14
assert.match(text, /15 Karten sind jetzt fällig/);
assert.match(text, /22 von 50 Karten/);
assert.match(text, /seit 3 Tagen dabei/);
await page.click("#stats summary");
assert.equal(await page.locator("#stats-table tbody tr").count(), 7);
await page.screenshot({ path: `${out}/statistik.png`, fullPage: true });
// Serie ausblenden: weder in der Karte noch bei den Kennzahlen
await page.goto(`${t.base}/#einstellungen`);
await page.click("role=tab[name='Lernen']");
await page.uncheck("#show-streak");
await page.waitForFunction(() => window.__CALLS.some((c) => c[0] === "settings_set_streak" && c[1].show === false));
await page.goto(`${t.base}/#heute`);
await t.close();
assert.deepEqual(t.errors, []);
// Lernzeit: nach der letzten Karte wird die Sitzung gespeichert
const t2 = await start();
const p2 = await t2.page();
await p2.goto(`${t2.base}/#lernen`);
await p2.click(".pick >> nth=0");
await p2.waitForSelector("#reveal");
for (let i = 0; i < 2; i++) {
  await p2.keyboard.press("Space");
  await p2.waitForSelector(".rate .primary");
  await p2.keyboard.press("3");
  await p2.waitForTimeout(100);
}
await p2.waitForSelector("text=Geschafft");
const saved = await p2.evaluate(() => window.__CALLS.find((c) => c[0] === "study_session_save")?.[1]);
assert.equal(saved.cards, 2);
assert.equal(saved.subjectId, "s1");
assert.ok(saved.durationSecs >= 0 && saved.durationSecs < 60);
await t2.close();
assert.deepEqual(t2.errors, []);
console.log("Statistik ok");
