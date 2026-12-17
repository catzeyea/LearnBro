// Gamification (#188): XP für Lektionen, Serie und XP auf der Startseite, bleiben gespeichert, Animation respektiert reduzierte Bewegung.
import assert from "node:assert/strict";
import { start } from "./harness.mjs";

const out = process.argv[2] ?? "/tmp/shots";
const t = await start();
async function lesson(page) {
  await page.goto(`${t.base}/#lernen`);
  await page.click(".pick >> nth=0");
  await page.waitForSelector("#reveal");
  for (let n = 0; n < 2; n++) { await page.keyboard.press("Space"); await page.keyboard.press("3"); await page.waitForTimeout(80); }
  await page.waitForSelector("#xp-line");
}
const page = await t.page({ height: 900 });
await page.goto(`${t.base}/#heute`);
await page.waitForSelector("#st-xp");
assert.match(await page.textContent("#st-streak"), /3\s*Tage in Folge/);
assert.equal((await page.textContent("#st-xp b")).trim(), "0");
await lesson(page);
await page.waitForFunction(() => document.querySelector("#xp-gained").textContent === "14");
assert.match(await page.textContent("#xp-line"), /\+14 XP/);
assert.equal(await page.locator(".confetti i").count() > 0, true);
await page.screenshot({ path: `${out}/gamification-fertig.png` });
// Bleibt gespeichert und ist auf der Startseite sichtbar (auch nach Neuladen)
await page.goto(`${t.base}/#heute`);
await page.reload();
await page.waitForSelector("#st-xp");
assert.equal((await page.textContent("#st-xp b")).trim(), "14");
assert.match(await page.textContent("#st-xp"), /\+14 heute/);
await lesson(page);
await page.goto(`${t.base}/#heute`);
await page.waitForSelector("#st-xp");
assert.equal((await page.textContent("#st-xp b")).trim(), "28");
await page.screenshot({ path: `${out}/gamification-heute.png` });
// Dunkel und reduzierte Bewegung: keine Konfetti-Animation, Zahl sofort am Ende
const calm = await t.page({ theme: "dark" });
await calm.emulateMedia({ reducedMotion: "reduce" });
await lesson(calm);
assert.equal((await calm.textContent("#xp-gained")).trim(), "14");
assert.equal(await calm.evaluate(() => getComputedStyle(document.querySelector(".confetti")).display), "none");
assert.match(await calm.evaluate(() => getComputedStyle(document.querySelector(".lesson-done")).animationName), /none|pop/);
assert.match(await calm.evaluate(() => getComputedStyle(document.querySelector(".lesson-done")).animationDuration), /^0s|0\.0?0?1?s|1e-05s/);
await t.close();
assert.deepEqual(t.errors, []);
console.log("Gamification ok");
