// Onboarding und Leerzustände (#197): 3 Schritte, überspringbar, erscheint nur einmal; jede leere Ansicht erklärt und bietet eine Aktion; Symbole sind beschriftet.
import assert from "node:assert/strict";
import { start } from "./harness.mjs";

const out = process.argv[2] ?? "/tmp/shots";
const t = await start();
// 1. Erster Start: Dialog mit höchstens 4 Schritten
const page = await t.page({ scenario: "leer", onboarding: true });
await page.goto(`${t.base}/#heute`);
await page.waitForSelector("dialog#onboarding[open]");
assert.match(await page.textContent("#onb-step"), /Schritt 1 von 3/);
assert.equal(await page.locator("#onb-back").count(), 0);
await page.screenshot({ path: `${out}/onboarding-1.png` });
await page.click("#onb-next");
assert.match(await page.textContent("#onb-step"), /Schritt 2 von 3/);
await page.click("#onb-back");
assert.match(await page.textContent("#onb-step"), /Schritt 1 von 3/);
await page.click("#onb-next"); await page.click("#onb-next");
assert.equal((await page.textContent("#onb-next")).trim(), "Los geht’s");
await page.click("#onb-next");
await page.waitForFunction(() => location.hash === "#material");
assert.equal(await page.evaluate(() => localStorage.getItem("lb.onboarding.gesehen")), "1");
// Kommt nicht wieder von selbst
await page.goto(`${t.base}/#heute`); await page.reload();
await page.waitForSelector("#hero-go");
assert.equal(await page.locator("dialog#onboarding").count(), 0);
// 2. Überspringen per Knopf und per Esc, danach bleibt man auf der Startseite
const skip = await t.page({ scenario: "leer", onboarding: true });
await skip.goto(`${t.base}/#heute`);
await skip.waitForSelector("#onb-skip");
await skip.click("#onb-skip");
await skip.waitForSelector("dialog#onboarding", { state: "detached" });
assert.equal(await skip.evaluate(() => location.hash), "#heute");
assert.equal(await skip.evaluate(() => localStorage.getItem("lb.onboarding.gesehen")), "1");
const esc = await t.page({ scenario: "leer", onboarding: true });
await esc.goto(`${t.base}/#heute`);
await esc.waitForSelector("dialog#onboarding[open]");
await esc.keyboard.press("Escape");
await esc.waitForSelector("dialog#onboarding", { state: "detached" });
// Wieder ansehen über Hilfe
await esc.goto(`${t.base}/#hilfe`);
await esc.click("#onb-again");
await esc.waitForSelector("dialog#onboarding[open]");
await esc.keyboard.press("Escape");
// Wer schon Material hat, bekommt es nicht aufgedrängt
const old = await t.page({ onboarding: true });
await old.goto(`${t.base}/#heute`);
await old.waitForSelector("#hero-go");
assert.equal(await old.locator("dialog#onboarding").count(), 0);
// 3. Leerzustände: Erklärung und passende Aktion
for (const hash of ["lernen", "fragen", "lernzettel", "pruefung", "arbeiten", "faecher"]) {
  const p = await t.page({ scenario: "leer" });
  await p.goto(`${t.base}/#${hash}`);
  await p.waitForSelector("main .empty");
  const e = p.locator("main .empty").first();
  assert.ok((await e.locator("p").first().textContent()).length > 20, `${hash}: Erklärung fehlt`);
  assert.ok((await e.locator("button, a").count()) >= 1, `${hash}: Aktion fehlt`);
}
// 4. Unklare Symbole haben eine Beschriftung: Knöpfe und Links ohne sichtbaren Text brauchen aria-label oder title
for (const [scenario, hashes] of [["lernen", ["heute", "lernen", "arbeiten", "faecher", "fach/s1/uebersicht", "material", "lernzettel", "pruefung", "fragen", "einstellungen", "hilfe"]], ["leer", ["heute"]]]) {
  for (const hash of hashes) {
    const p = await t.page({ scenario });
    await p.goto(`${t.base}/#${hash}`);
    await p.waitForTimeout(350);
    const bad = await p.evaluate(() => [...document.querySelectorAll("button, a[href], [role=button]")].filter((e) => e.offsetParent && !e.textContent.trim() && !e.getAttribute("aria-label") && !e.getAttribute("title") && !e.getAttribute("aria-labelledby")).map((e) => e.outerHTML.slice(0, 80)));
    assert.deepEqual(bad, [], `${scenario}/${hash}: Symbol ohne Beschriftung`);
    await p.close();
  }
}
assert.deepEqual(t.errors, [], "Konsolenfehler");
await t.close();
console.log("Onboarding ok");
