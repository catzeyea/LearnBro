// Lektionsansicht (#187): Fortschritt oben, Prüfen unten, Feedback mit Lösung, Zusammenfassung, Abbruch mit Rückfrage.
import assert from "node:assert/strict";
import { start } from "./harness.mjs";

const out = process.argv[2] ?? "/tmp/shots";
const t = await start();
for (const [theme, width] of [["light", 1000], ["dark", 1000], ["light", 390]]) {
  const page = await t.page({ theme, width, height: 800 });
  await page.goto(`${t.base}/#lernen`);
  await page.waitForSelector(".pick");
  await page.click(".pick >> nth=0");
  await page.waitForSelector("#reveal");
  assert.equal((await page.textContent("#reveal")).trim().startsWith("Prüfen"), true);
  assert.equal(await page.getAttribute(".lesson-top [role=progressbar]", "aria-valuenow"), "0");
  assert.match(await page.textContent(".lesson-count"), /Karte 1 von 2/);
  await page.screenshot({ path: `${out}/lektion-frage-${theme}-${width}.png` });
  // Falsch eingetippt: rotes Feedback mit richtiger Lösung
  await page.check("#typemode");
  await page.fill("#typed", "keine Ahnung");
  await page.click("#reveal");
  await page.waitForSelector("#feedback.bad");
  assert.match(await page.textContent("#feedback .solution"), /Open Platform Communications/);
  await page.screenshot({ path: `${out}/lektion-falsch-${theme}-${width}.png` });
  await page.keyboard.press("3");
  await page.waitForSelector("#reveal");
  assert.equal(await page.getAttribute(".lesson-top [role=progressbar]", "aria-valuenow"), "1");
  // Richtig eingetippt: grünes Feedback
  await page.fill("#typed", "Die Anforderungen des Auftraggebers.");
  await page.click("#reveal");
  await page.waitForSelector("#feedback.ok");
  await page.screenshot({ path: `${out}/lektion-richtig-${theme}-${width}.png` });
  await page.keyboard.press("3");
  // Zusammenfassung am Ende
  await page.waitForSelector("#summary");
  assert.match(await page.textContent("#summary"), /Karten gelernt/);
  await page.screenshot({ path: `${out}/lektion-fertig-${theme}-${width}.png` });
  assert.equal(await page.evaluate(() => document.body.classList.contains("lesson-mode")), false);
  assert.ok((await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth)) <= 1, "nicht zu breit");
  await page.close();
}
// Abbruch erst nach Rückfrage
const page = await t.page();
await page.goto(`${t.base}/#lernen`);
await page.click(".pick >> nth=0");
await page.waitForSelector("#reveal");
await page.keyboard.press("Space");
await page.keyboard.press("3");
await page.waitForSelector("#reveal");
await page.click("#end");
await page.waitForSelector("#end-yes");
await page.click("#end-no");
await page.waitForSelector("#reveal");
await page.click("#end"); await page.click("#end-yes");
await page.waitForSelector(".pick");
await t.close();
assert.deepEqual(t.errors, []);
console.log("Lektionsansicht ok");
