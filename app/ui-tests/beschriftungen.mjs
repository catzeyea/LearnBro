// Selbsterklärende Oberfläche: jede Seite sagt, wofür sie da ist; Menü, Bewertungsknöpfe und Fehler erklären sich.
import assert from "node:assert/strict";
import { start } from "./harness.mjs";

const out = process.argv[2] ?? "/tmp/shots";
const t = await start();
const page = await t.page();
// Menü: jeder Eintrag hat eine Beschreibung als Tooltip
await page.goto(`${t.base}/#heute`);
await page.waitForSelector("#navlist a:not(.subj)");
const titles = await page.locator("#navlist a:not(.subj)").evaluateAll((as) => as.map((a) => a.title));
assert.equal(titles.length, 6);
for (const x of titles) assert.ok(x.length > 20, `Tooltip fehlt: ${x}`);
// Jede Seite hat eine Einleitung „wofür ist das“
for (const id of ["heute", "lernen", "material", "lernzettel", "pruefung", "fragen", "hilfe", "einstellungen"]) {
  await page.goto(`${t.base}/#${id}`);
  await page.waitForSelector("main h1");
  const lead = await page.locator("main .lead").first().textContent();
  assert.ok(lead && lead.length > 40, `${id}: Einleitung zu kurz`);
}
// Bewertungsknöpfe erklären, wann die Karte wiederkommt
await page.goto(`${t.base}/#lernen`);
await page.click(".picker .pick >> nth=0");
await page.waitForSelector("button:has-text('Antwort zeigen')");
await page.click("button:has-text('Antwort zeigen')");
const tips = await page.locator(".rate button").evaluateAll((bs) => bs.map((b) => b.title));
assert.equal(tips.length, 4);
for (const x of tips) assert.ok(x.length > 10);
assert.match(await page.getAttribute("button.link:has-text('fehlerhaft')", "title"), /nicht mehr abgefragt/);
await page.screenshot({ path: `${out}/beschriftungen-lernen.png` });

// Fehler: Erklärung und Knopf zur passenden Stelle
const bad = (msg) => `window.__HANDLERS = { home: () => ({ subjects: [{ id: "s1", name: "LF7 (Testdaten)", items: 3, chunks: 50, cards: 0, due: 0, sheets: 0 }], today: 0, streak_days: 0, next_action: "make_cards", next_subject: "LF7 (Testdaten)", next_subject_id: "s1", next_count: 50 }), sheet_list: () => [], make_cards: () => { throw ${JSON.stringify(msg)}; } };`;
let p2 = await t.page({ handlers: bad("Ollama nicht erreichbar (Verbindung abgelehnt)") });
await p2.goto(`${t.base}/#lernen`);
await p2.click("button.primary:has-text('Karten erzeugen')");
await p2.waitForSelector(".errbox");
assert.match(await p2.textContent(".errbox"), /Prüfe, ob die KI eingerichtet ist/);
await p2.click(".errbox button:has-text('KI-Einstellungen öffnen')");
await p2.waitForSelector("h1:has-text('Einstellungen')");
p2 = await t.page({ handlers: bad("Moodle: Anmeldung abgelehnt") });
await p2.goto(`${t.base}/#lernen`);
await p2.click("button.primary:has-text('Karten erzeugen')");
await p2.waitForSelector(".errbox button:has-text('Zu „Material“')");
await t.close();
assert.deepEqual(t.errors, []);
console.log("Beschriftungen ok");
