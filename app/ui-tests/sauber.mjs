// Besucht jede Seite in jedem Zustand und sucht nach Programmierfehlern, die man sieht:
// „false“, „undefined“, „null“, „NaN“, „[object …]“ im Text.
import assert from "node:assert/strict";
import { start } from "./harness.mjs";

const t = await start();
const bad = /\b(false|undefined|null|NaN)\b|\[object/;
for (const scenario of ["leer", "lernen", "fertig"]) {
  for (const hash of ["heute", "lernen", "material", "lernzettel", "pruefung", "fragen", "einstellungen"]) {
    const page = await t.page({ scenario });
    await page.goto(`${t.base}/#${hash}`);
    await page.waitForTimeout(400);
    const text = await page.locator("main").innerText();
    assert.ok(!bad.test(text), `${scenario}/${hash}: verdächtiger Text: ${text.match(bad)?.[0]}`);
    await page.close();
  }
}
await t.close();
assert.deepEqual(t.errors, []);
console.log("Sauber: keine verdächtigen Texte");
