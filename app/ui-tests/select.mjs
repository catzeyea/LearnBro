// Eigene Auswahlliste: Tastatur, Tippen, Suche, Mehrfachauswahl, Flip nach oben, Anbindung ans echte <select>.
import assert from "node:assert/strict";
import { start } from "./harness.mjs";

const out = process.argv[2] ?? "/tmp/shots";
const t = await start();
const page = await t.page({ height: 400 });
await page.goto(`${t.base}/#hilfe`);
await page.waitForSelector("main");
await page.evaluate(() => {
  const box = document.createElement("div");
  box.id = "lab";
  box.style.cssText = "margin-top:230px";
  box.innerHTML = `<select id="s1" aria-label="KI"><option value="a" data-sub="Cloud" data-icon="☁">Claude</option><option value="b" data-sub="lokal">gpt-oss:20b</option><option value="c">Bonn</option></select>
    <select id="s2" aria-label="Modell">${Array.from({ length: 12 }, (_, i) => `<option value="m${i}">Modell ${i}</option>`).join("")}</select>
    <select id="s3" multiple aria-label="Materialien"><option value="x">Skript</option><option value="y">Folien</option></select>`;
  document.querySelector("main").append(box);
  window.__changes = [];
  document.querySelector("#s1").addEventListener("change", (e) => window.__changes.push(e.target.value));
});
await page.waitForSelector(".dd-btn >> nth=2");
await page.waitForTimeout(300); // Ansicht hat fertig gerendert
// Auslöser hat Name, Rolle und zeigt die Auswahl
const btn = page.locator("#lab .dd >> nth=0").locator(".dd-btn");
assert.equal(await btn.getAttribute("role"), "combobox");
assert.equal(await btn.getAttribute("aria-label"), "KI");
assert.equal((await btn.textContent()).trim(), "Claude▾");
// Tastatur: öffnen, Pfeil runter, Enter wählt; Fokus kehrt zurück
await btn.focus();
await page.keyboard.press("ArrowDown");
assert.equal(await btn.getAttribute("aria-expanded"), "true");
assert.match(await page.textContent("#lab .dd-pop"), /Cloud/);
await page.keyboard.press("ArrowDown");
await page.keyboard.press("Enter");
assert.equal(await page.inputValue("#s1"), "b");
assert.deepEqual(await page.evaluate(() => window.__changes), ["b"]);
assert.equal(await page.evaluate(() => document.activeElement.className.includes("dd-btn")), true);
// Esc schließt, Tippen springt (B → Bonn), programmatisch gesetzter Wert wird angezeigt
await page.keyboard.press("Space");
await page.keyboard.press("Escape");
assert.equal(await btn.getAttribute("aria-expanded"), "false");
await page.keyboard.press("b");
assert.equal(await page.inputValue("#s1"), "c");
await page.evaluate(() => { document.querySelector("#s1").value = "a"; });
assert.match(await btn.textContent(), /Claude/);
// Das Popover liegt im Fenster und klappt nach oben, wenn unten kein Platz ist
await btn.scrollIntoViewIfNeeded(); // sonst scrollt der Klick die Seite und schließt das Popover wieder
await page.waitForTimeout(200);
await btn.click();
const r = await page.locator("#lab .dd-pop >> nth=0").boundingBox();
assert.ok(r.y >= 0 && r.y + r.height <= 400, `Popover im Fenster: ${JSON.stringify(r)}`);
await page.screenshot({ path: `${out}/select-offen.png` });
await page.keyboard.press("Escape");
// Lange Listen: Suche
await page.locator("#lab .dd >> nth=1").locator(".dd-btn").click();
await page.fill(".dd-search", "Modell 1");
assert.equal(await page.locator(".dd-pop:not([hidden]) .dd-opt").count(), 3);
await page.keyboard.press("Enter");
assert.equal(await page.inputValue("#s2"), "m1");
// Mehrfachauswahl
await page.locator("#lab .dd >> nth=2").locator(".dd-btn").click();
await page.click(".dd-pop:not([hidden]) .dd-opt >> nth=0");
await page.click(".dd-pop:not([hidden]) .dd-opt >> nth=1");
assert.deepEqual(await page.evaluate(() => [...document.querySelector("#s3").selectedOptions].map((o) => o.value)), ["x", "y"]);
assert.match(await page.locator("#lab .dd >> nth=2").locator(".dd-btn").textContent(), /2 ausgewählt/);
await page.keyboard.press("Escape");
// Playwright-Werkzeug selectOption funktioniert weiter (gleiche API)
await page.selectOption("#s1", "b");
assert.match(await btn.textContent(), /gpt-oss/);
// Echte Seiten: keine native Darstellung mehr, Auswahl in der Einstellungen-Ansicht
await page.goto(`${t.base}/#einstellungen`);
await page.waitForSelector(".dd-btn");
assert.ok((await page.locator("select:not(.sr-only)").count()) === 0, "kein sichtbares natives select");
await t.close();
assert.deepEqual(t.errors, []);
console.log("Auswahlliste ok");
