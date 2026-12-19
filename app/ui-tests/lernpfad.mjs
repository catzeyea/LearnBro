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
    // Antippen zeigt Inhalt und Startaktion, gestartet wird erst dort (#199)
    await page.locator("#lernpfad .node.current").first().click();
    await page.waitForSelector(".node-detail:not([hidden])");
    assert.equal(await page.locator("#reveal").count(), 0, "Antippen startet noch nicht");
    assert.match(await page.textContent(".node-detail:not([hidden])"), /fällige Karte/);
    assert.equal(await page.locator(".node.current[aria-expanded=true]").count(), 1);
    await page.screenshot({ path: `${out}/lernpfad-detail.png`, fullPage: true });
    await page.click(".node-detail:not([hidden]) button.primary");
    await page.waitForSelector("#reveal");
  }
  await page.screenshot({ path: `${out}/lernpfad-${theme}.png`, fullPage: true });
  await page.close();
}
// Status: offen, begonnen, abgeschlossen (als Text), aktuelle Station hervorgehoben
{
  const p = await t.page({ scenario: "lernen" });
  await p.goto(`${t.base}/#heute`);
  await p.waitForSelector("#lernpfad .node");
  const first = p.locator("#lernpfad .node.current").first();
  assert.equal(await first.getAttribute("data-status"), "offen");
  assert.equal(await p.locator("#lernpfad .node-start").first().textContent(), "Start");
  assert.match(await first.getAttribute("aria-label"), /offen, als Nächstes empfohlen/);
  assert.ok((await p.locator("#lernpfad .node-status").first().textContent()).length > 3, "Status als Text");
  // Eine Karte bewerten und die Lektion verlassen: begonnen
  await first.click();
  await p.click(".node-detail:not([hidden]) button.primary");
  await p.waitForSelector("#reveal");
  await p.keyboard.press("Space"); await p.keyboard.press("3"); await p.waitForTimeout(100);
  await p.click("#end");
  const dlg = p.locator("button:has-text('Beenden')").last();
  if (await dlg.count()) await dlg.click().catch(() => {});
  await p.goto(`${t.base}/#heute`);
  await p.waitForSelector("#lernpfad .node");
  const again = p.locator("#lernpfad .node.current").first();
  assert.equal(await again.getAttribute("data-status"), "begonnen");
  assert.equal(await p.locator("#lernpfad .node-start").first().textContent(), "Weiter");
  await again.click();
  assert.equal((await p.textContent(".node-detail:not([hidden]) button.primary")).trim(), "Weitermachen");
  assert.match(await p.textContent(".node-detail:not([hidden]) .tag"), /begonnen/);
  // Esc schließt die Detailkarte, Fokus kehrt zur Station zurück
  await p.keyboard.press("Tab"); await p.keyboard.press("Escape");
  assert.equal(await p.locator(".node-detail:not([hidden])").count(), 0);
  assert.equal(await p.evaluate(() => document.activeElement.classList.contains("node")), true);
  // Nochmaliges Antippen schließt ebenfalls
  await again.click(); await again.click();
  assert.equal(await p.locator(".node-detail:not([hidden])").count(), 0);
  await p.close();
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
