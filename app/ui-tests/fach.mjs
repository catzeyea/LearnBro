// Fachzentrierte Navigation: Fächerliste im Menü, Fachseite mit Tabs, Fach bleibt beim Tabwechsel, Fach anlegen/umbenennen/löschen.
import assert from "node:assert/strict";
import { start } from "./harness.mjs";

const out = process.argv[2] ?? "/tmp/shots";
const t = await start();
const page = await t.page();
// Fach öffnen: Chat ist der Einstieg, rechts die Studio-Leiste
await page.goto(`${t.base}/#fach/s1/fragen`);
await page.waitForSelector("#studio-lernen");
assert.equal(await page.locator("aside.studio li").count(), 3);
await page.click("#studio-lernen");
await page.waitForSelector("#tab-lernen[aria-selected=true]");
await page.goto(`${t.base}/#fach/s1/uebersicht`);
await page.waitForSelector("#fachname");
assert.equal(await page.textContent("#fachname"), "LF7 (Testdaten)");
// Menü: Fächer als Unterpunkte, aktuelles Fach markiert
assert.equal(await page.getAttribute("#nav-fach-s1", "aria-current"), "page");
assert.equal(await page.locator("#navlist a.subj").count(), 2);
await page.screenshot({ path: `${out}/fach-uebersicht.png` });
// Tabs wechseln, das Fach bleibt, keine eigene Fach-Auswahl mehr
for (const [tab, marker] of [["Quellen", "text=Was LearnBro gelesen hat"], ["Lernen", "text=LF7 Lernzettel Netzwerke"], ["Chat", "textarea"], ["Üben", "text=Übungsblatt Netzwerke"]]) {
  await page.click(`role=tab[name='${tab}']`);
  await page.waitForSelector(marker);
  assert.equal(await page.textContent("#fachname"), "LF7 (Testdaten)");
  assert.equal(await page.locator("main select[aria-label=Fach]:visible").count(), 0, `${tab}: keine Fach-Auswahl`);
}
// Direktlink und Zurück-Taste
await page.goBack();
await page.waitForSelector("#tab-fragen[aria-selected=true]");
await page.goto(`${t.base}/#fach/s1/karten`);
await page.waitForSelector("#startstudy");
// Der Tab „Lernen“ bündelt Lernzettel und Karten: alter Karten-Link landet dort, beide Bereiche sind da.
assert.equal(await page.getAttribute("#tab-lernen", "aria-selected"), "true");
await page.waitForSelector("#lernen-zettel >> text=LF7 Lernzettel Netzwerke");
assert.equal(await page.locator("#lernen-karten #startstudy").count(), 1);
assert.equal(await page.locator("role=tab[name='Karten']").count(), 0);
await page.click("#startstudy");
await page.waitForSelector("#reveal");
assert.equal(await page.locator("#lernen-zettel").isHidden(), true, "Lernzettel während der Sitzung ausgeblendet");
await page.click("#end");
await page.waitForSelector("#startstudy");
assert.equal(await page.locator("#lernen-zettel").isHidden(), false);
await page.click("#startstudy");
await page.waitForSelector("#reveal");
await page.screenshot({ path: `${out}/fach-karten.png` });
// Im Fokusmodus ist das Menü ausgeblendet (#196), erst nach dem Beenden wieder da
assert.equal(await page.isVisible("#nav-fach-s2"), false);
await page.click("#end");
await page.waitForSelector("#startstudy");
// Zweites Fach
await page.click("#nav-fach-s2");
await page.waitForSelector("text=Wirtschaft (Testdaten)");
// Fächer-Seite: anlegen, umbenennen, löschen
await page.click("#nav-faecher");
await page.waitForSelector("#fachlist");
await page.fill("#newfach", "Informatik");
await page.click("#addfach");
await page.waitForSelector("#fachname:has-text('Informatik')");
assert.equal(await page.locator("#navlist a.subj").count(), 3);
await page.click("#nav-faecher");
await page.click("button[aria-label='Informatik umbenennen']");
await page.fill("input[aria-label='Neuer Name']", "Informatik 2");
await page.click("button:has-text('Speichern')");
await page.waitForSelector("text=Informatik 2");
await page.click("button[aria-label='Informatik 2 löschen']");
await page.click("#delete-yes");
await page.waitForFunction(() => document.querySelectorAll("#navlist a.subj").length === 2);
// Fach mit Material lässt sich nicht löschen
await page.click("button[aria-label='LF7 (Testdaten) löschen']");
await page.click("#delete-yes");
await page.waitForSelector("#toast:has-text('noch Material')");
await page.setViewportSize({ width: 600, height: 800 });
await page.screenshot({ path: `${out}/faecher-schmal.png` });
await t.close();
assert.deepEqual(t.errors, []);
console.log("Fachseite ok");
