// Hauptnavigation (#193): vier Bereiche, jede Funktion in höchstens 3 Klicks, aktiver Bereich markiert, schmal und breit.
import assert from "node:assert/strict";
import { start } from "./harness.mjs";

const out = process.argv[2] ?? "/tmp/shots";
const t = await start();
const page = await t.page();
await page.goto(`${t.base}/#heute`);
await page.waitForSelector("#area-lernen");
// Vier Bereiche mit Überschrift, jede Menüzeile gehört zu genau einem
const groups = await page.locator("#navlist .nav-group").allTextContents();
assert.deepEqual(groups, ["Lernen", "Inhalte", "Fortschritt", "Profil"]);
const owner = await page.evaluate(() => { const m = {}; let g = null; for (const li of document.querySelectorAll("#navlist > li")) { if (li.classList.contains("nav-group")) g = li.textContent; else { const a = li.querySelector(":scope > a"); if (a) m[a.id] = g; } } return m; });
assert.deepEqual(owner, { "nav-heute": "Lernen", "nav-lernen": "Lernen", "nav-faecher": "Inhalte", "nav-arbeiten": "Inhalte", "nav-fortschritt": "Fortschritt", "nav-einstellungen": "Profil", "nav-hilfe": "Profil" });
// Jede Funktion in höchstens 3 Klicks: Menüseiten mit 1, Fachfunktionen über Fächer → Fach → Tab
for (const id of ["heute", "lernen", "faecher", "arbeiten", "fortschritt", "einstellungen", "hilfe"]) {
  await page.click(`#nav-${id}`);
  await page.waitForFunction((i) => document.getElementById(`nav-${i}`).getAttribute("aria-current") === "page", id);
  assert.equal(await page.locator("#navlist [aria-current=page]").count(), 1, "genau ein aktiver Punkt");
}
await page.click("#nav-fortschritt");
await page.waitForSelector("h1:has-text('Fortschritt')");
await page.waitForSelector("#stats");
await page.click("#nav-faecher");
await page.click("#nav-fach-s1");
for (const tab of ["Quellen", "Lernen", "Chat", "Üben"]) { await page.click(`role=tab[name='${tab}']`); await page.waitForSelector("#fachname"); }
// Schmal: untere Leiste mit den Bereichen, Hilfe im Menü, keine Gruppenüberschriften
const narrow = await t.page({ width: 360 });
await narrow.goto(`${t.base}/#heute`);
await narrow.waitForSelector("#navlist");
assert.equal(await narrow.locator("#navlist .nav-group").first().isVisible(), false);
assert.equal(await narrow.isVisible("#nav-fortschritt"), true);
assert.equal(await narrow.isVisible("#nav-hilfe-m"), false);
await narrow.click("#navtoggle");
await narrow.click("#nav-hilfe-m");
await narrow.waitForSelector("h1:has-text('Hilfe')");
const w = await narrow.evaluate(() => [...document.querySelectorAll("#navlist a")].filter((a) => a.offsetParent).map((a) => Math.round(a.getBoundingClientRect().width)));
assert.ok(w.every((x) => x >= 44), `Leistenpunkte zu schmal: ${w}`);
await page.goto(`${t.base}/#fortschritt`); await page.waitForSelector("#stats");
await page.screenshot({ path: `${out}/navigation.png` });
await narrow.goto(`${t.base}/#fortschritt`); await narrow.waitForSelector("#stats");
await narrow.screenshot({ path: `${out}/navigation-schmal.png` });
assert.deepEqual(t.errors, [], "Konsolenfehler");
await t.close();
console.log("Navigation ok");
