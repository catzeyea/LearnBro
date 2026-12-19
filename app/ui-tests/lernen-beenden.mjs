// Bug #123: Aus der Lernsitzung kommt man immer heraus (Beenden, Esc, Menüklick), kein Auto-Sprung, Tastenkürzel räumen auf.
import assert from "node:assert/strict";
import { start } from "./harness.mjs";

const out = process.argv[2] ?? "/tmp/shots";
const t = await start();
const one = { id: "s1", name: "LF7 (Testdaten)", items: 6, chunks: 120, cards: 40, due: 2, sheets: 1 };
const page = await t.page({ handlers: `window.__HANDLERS = { home: () => ({ subjects: [${JSON.stringify(one)}], daily_goal: 20, today: 5, streak_days: 3, next_action: "study", next_subject: "LF7 (Testdaten)", next_subject_id: "s1", next_count: 2 }) };` });
const answers = () => page.evaluate(() => window.__CALLS.filter((c) => c[0] === "study_answer").length);

// Ein Fach mit fälligen Karten: Lernen zeigt die Auswahl, springt nicht in die Sitzung
await page.goto(`${t.base}/#lernen`);
await page.waitForSelector(".pick");
// „Weiter lernen“ auf der Startseite startet die Sitzung
await page.goto(`${t.base}/#heute`);
await page.click("#hero-go");
await page.waitForSelector("#reveal");
// Esc ohne bewertete Karte beendet sofort
await page.keyboard.press("Escape");
await page.waitForSelector(".pick");
// Beenden-Knopf
await page.click(".pick");
await page.waitForSelector("#end");
await page.click("#end");
await page.waitForSelector(".pick");
// Mit bewerteter Karte: Rückfrage; „Weiterlernen“ bleibt, „Beenden“ geht
await page.click(".pick");
await page.waitForSelector("#reveal");
await page.keyboard.press("Space");
await page.waitForSelector(".rate .primary");
await page.keyboard.press("3");
await page.waitForSelector("#reveal");
await page.keyboard.press("Escape");
await page.waitForSelector("#end-yes");
await page.screenshot({ path: `${out}/lernen-beenden.png` });
await page.click("#end-no");
await page.waitForSelector("#reveal");
await page.keyboard.press("Escape");
await page.click("#end-yes");
await page.waitForSelector(".pick");
// Im Fokusmodus ist das Menü ausgeblendet (#196); die Ansicht lässt sich per Schnellsuche (Strg+K) oder Adresse wechseln.
// Ein Wechsel auf den aktiven Bereich setzt zurück
await page.click(".pick");
await page.waitForSelector("#reveal");
assert.equal(await page.isVisible("#nav"), false);
await page.evaluate(() => { location.hash = "#heute"; });
await page.waitForSelector("#hero-go");
await page.goto(`${t.base}/#lernen`);
await page.waitForSelector(".pick");
// Menüwechsel räumt die Tastenkürzel auf: Leertaste und Ziffern bewerten nichts mehr
await page.click(".pick");
await page.waitForSelector("#reveal");
await page.keyboard.press("Control+k");
await page.waitForSelector("dialog#palette[open]");
await page.keyboard.type("Einstellungen");
await page.keyboard.press("Enter");
await page.waitForSelector("h1:has-text('Einstellungen')");
const before = await answers();
await page.keyboard.press("Space");
await page.keyboard.press("3");
await page.waitForTimeout(200);
assert.equal(await answers(), before);
// Prüfung abbrechen
await page.goto(`${t.base}/#pruefung`);
await page.click("text=Übungsblatt Netzwerke");
await page.click("text=Prüfung starten");
await page.waitForSelector("text=Welcher Standard");
await page.click("#cancel");
await page.click("#cancel-yes");
await page.waitForSelector("text=Übungsblatt Netzwerke");
await t.close();
assert.deepEqual(t.errors, []);
console.log("Lernsitzung verlassen ok");
