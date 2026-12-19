// Lernpfad auf der Startseite: Knoten, Zustände, frei wählbar, Navigation schmal/breit, Dunkelmodus.
import assert from "node:assert/strict";
import { start } from "./harness.mjs";

const out = process.argv[2] ?? "/tmp/shots";
const t = await start();
for (const theme of ["light", "dark"]) {
  const page = await t.page({ scenario: "lernen", theme, height: 900 });
  await page.goto(`${t.base}/#heute`);
  await page.waitForSelector("#lernpfad .node");
  assert.ok((await page.locator("#lernpfad .node").count()) >= 2, "mehrere Knoten");
  assert.equal(await page.locator("#lernpfad .node.current").count() >= 1, true, "aktuelle Lektion");
  assert.equal(await page.locator("#lernpfad .section-head").count() >= 1, true, "farbige Überschrift");
  if (theme === "light") {
    // Spätere Lektion ist frei wählbar (nicht deaktiviert)
    const later = page.locator("#lernpfad .node.later").first();
    if (await later.count()) assert.equal(await later.isDisabled(), false);
    // Status sichtbar, Tap zeigt Inhalt und Startaktion
    const current = page.locator("#lernpfad .node.current").first();
    assert.equal(await page.locator("#lernpfad .node-status").first().textContent(), "Offen");
    await current.click();
    assert.match(await page.locator("#lernpfad .node-detail").textContent(), /fällige Karte/);
    await current.click();
    assert.equal(await page.locator("#lernpfad .node-detail").count(), 0, "zweiter Tap schließt");
    await current.click();
    await page.locator("#lernpfad .node-go").click();
    await page.waitForSelector("#reveal");
  }
  await page.screenshot({ path: `${out}/lernpfad-${theme}.png`, fullPage: true });
  await page.close();
}
// Schmal: Navigation unten
const narrow = await t.page({ scenario: "lernen", width: 390, height: 800 });
await narrow.goto(`${t.base}/#heute`);
await narrow.waitForSelector("#lernpfad .node");
assert.equal(await narrow.evaluate(() => Math.round(document.getElementById("navlist").getBoundingClientRect().bottom) === innerHeight), true);
assert.ok((await narrow.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth)) <= 1, "nicht zu breit");
await narrow.screenshot({ path: `${out}/lernpfad-schmal.png` });
// Breit: Seitenleiste links
const wide = await t.page({ scenario: "lernen", width: 1200, height: 800 });
await wide.goto(`${t.base}/#heute`);
await wide.waitForSelector("#lernpfad .node");
assert.equal(await wide.evaluate(() => document.getElementById("nav").getBoundingClientRect().left), 0);
await t.close();
assert.deepEqual(t.errors, []);
console.log("Lernpfad ok");
