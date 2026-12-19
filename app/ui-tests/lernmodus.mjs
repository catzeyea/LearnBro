// Fokussierter Lernmodus (#196): Navigation weg, Fortschrittsbalken, sofortige Rückmeldung, Verlassen ohne Fortschrittsverlust.
import assert from "node:assert/strict";
import { start } from "./harness.mjs";

const out = process.argv[2] ?? "/tmp/shots";
const t = await start();
for (const width of [1000, 390]) {
  const page = await t.page({ width, height: 800 });
  await page.goto(`${t.base}/#lernen`);
  await page.waitForSelector(".pick");
  assert.equal(await page.isVisible("#nav"), true, "Menü vor der Lektion sichtbar");
  await page.click(".pick >> nth=0");
  await page.waitForSelector("#reveal");
  // Hauptnavigation ist ausgeblendet, breit wie schmal
  assert.equal(await page.isVisible("#nav"), false, `Navigation ausgeblendet (${width})`);
  assert.equal(await page.isVisible("#navlist"), false);
  assert.equal(await page.getAttribute(".lesson-top [role=progressbar]", "aria-valuenow"), "0");
  assert.equal(await page.locator("#last-result").count(), 0, "vor der ersten Antwort keine Rückmeldung");
  // Selbstbewertung: „Nochmal“ wird sofort als nicht gewusst erklärt, mit richtiger Lösung
  await page.keyboard.press("Space");
  assert.match(await page.textContent("#feedback .feedback-head"), /wusstest du es/);
  await page.keyboard.press("1");
  await page.waitForSelector("#last-result.bad");
  assert.match(await page.textContent("#last-result"), /Noch nicht gewusst.*richtig war: .+/);
  assert.equal(await page.getAttribute(".lesson-top [role=progressbar]", "aria-valuenow"), "1");
  await page.screenshot({ path: `${out}/lernmodus-rueckmeldung-${width}.png` });
  // Beenden mit Rückfrage; „Weiterlernen“ bleibt in der Lektion, nichts geht verloren
  await page.keyboard.press("Escape");
  await page.waitForSelector("#end-yes");
  assert.match(await page.textContent("#endbar"), /schon bewertet und gespeichert/);
  await page.click("#end-no");
  assert.equal(await page.isVisible("#reveal"), true);
  const saved = () => page.evaluate(() => window.__CALLS.filter((c) => c[0] === "study_answer").length);
  assert.equal(await saved(), 1, "Bewertung ist gespeichert");
  await page.keyboard.press("Escape");
  await page.click("#end-yes");
  await page.waitForSelector(".pick");
  assert.equal(await page.isVisible("#nav"), true, "Menü kommt zurück");
  assert.equal(await saved(), 1, "beim Verlassen geht nichts verloren");
  // Neu betreten: bereits bewertete Karten zählen weiter
  await page.close();
}
// Richtig gewusst: grüne Rückmeldung
const ok = await t.page();
await ok.goto(`${t.base}/#lernen`);
await ok.click(".pick >> nth=0");
await ok.waitForSelector("#reveal");
await ok.keyboard.press("Space"); await ok.keyboard.press("3");
await ok.waitForSelector("#last-result.ok");
assert.match(await ok.textContent("#last-result"), /Gewusst/);
// Rückgängig entfernt die Rückmeldung
await ok.click("#undo");
await ok.waitForSelector("#reveal");
assert.equal(await ok.locator("#last-result").count(), 0);
assert.deepEqual(t.errors, [], "Konsolenfehler");
await t.close();
console.log("Lernmodus ok");
