// Tagesziel erreicht (#198): kurze, überspringbare Bestätigung, einmal pro Tag, ohne Animation bei reduzierter Bewegung.
import assert from "node:assert/strict";
import { start } from "./harness.mjs";

const out = process.argv[2] ?? "/tmp/shots";
const t = await start();
const s1 = { id: "s1", name: "LF7 (Testdaten)", items: 6, chunks: 120, cards: 40, due: 5, sheets: 1 };
const home = (today) => `window.__HANDLERS = { home: () => ({ subjects: [${JSON.stringify(s1)}], daily_goal: 20, today: ${today}, streak_days: 4, next_action: "study", next_subject: "LF7 (Testdaten)", next_subject_id: "s1", next_count: 5 }) };`;
async function lesson(page) {
  await page.goto(`${t.base}/#heute`);
  await page.waitForSelector("#hero-go");
  await page.goto(`${t.base}/#lernen`);
  await page.waitForSelector(".pick");
  await page.click(".pick >> nth=0");
  await page.waitForSelector("#reveal");
  for (let n = 0; n < 2; n++) { await page.keyboard.press("Space"); await page.keyboard.press("3"); await page.waitForTimeout(80); }
  await page.waitForSelector("#xp-line");
}
// Ziel 20, heute 19, zwei Karten gelernt → erreicht
const page = await t.page({ height: 900, handlers: home(19) });
await lesson(page);
await page.waitForSelector("#goal-celebrate");
assert.match(await page.textContent("#goal-celebrate"), /Tagesziel geschafft.*20 Karten.*Serie: 4 Tage/s);
await page.screenshot({ path: `${out}/tagesziel-feier.png` });
await page.click("#goal-skip");
assert.equal(await page.locator("#goal-celebrate").count(), 0, "überspringbar");
// Nur einmal pro Tag
await lesson(page);
assert.equal(await page.locator("#goal-celebrate").count(), 0);
// Esc überspringt ebenfalls (neuer Tag simuliert)
await page.evaluate(() => localStorage.removeItem("lb.goal.gefeiert"));
await lesson(page);
await page.waitForSelector("#goal-celebrate");
await page.keyboard.press("Escape");
await page.waitForSelector("#goal-celebrate", { state: "detached" });
// Fortschritt je Fach auf der Startseite: Balken mit Zahl
await page.goto(`${t.base}/#heute`);
await page.waitForSelector("td.prog .meter");
assert.match(await page.textContent("td.prog"), /88 %/);
assert.equal(await page.getAttribute("td.prog [role=progressbar]", "aria-valuenow"), "35");
// Ziel schon vorher erreicht oder noch weit weg: keine Feier
const far = await t.page({ handlers: home(3) });
await lesson(far);
assert.equal(await far.locator("#goal-celebrate").count(), 0);
const before = await t.page({ handlers: home(25) });
await lesson(before);
assert.equal(await before.locator("#goal-celebrate").count(), 0);
// Reduzierte Bewegung: keine Animation, bleibt bis „Weiter“
const calm = await t.page({ handlers: home(19) });
await calm.emulateMedia({ reducedMotion: "reduce" });
await lesson(calm);
await calm.waitForSelector("#goal-celebrate");
assert.equal(await calm.evaluate(() => getComputedStyle(document.querySelector("#goal-celebrate")).animationName), "none");
assert.deepEqual(t.errors, [], "Konsolenfehler");
await t.close();
console.log("Tagesziel-Feier ok");
