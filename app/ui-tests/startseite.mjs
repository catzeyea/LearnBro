// Startseite (#195): „Weiterlernen“ führt zur zuletzt bearbeiteten Lerneinheit, „Zuletzt genutzt“, klarer Einstieg für neue Nutzer.
import assert from "node:assert/strict";
import { start } from "./harness.mjs";

const out = process.argv[2] ?? "/tmp/shots";
const t = await start();
const s = (id, name, due) => ({ id, name, items: 3, chunks: 50, cards: 20, due, sheets: 0 });
const subjects = [s("s1", "Mathe (Testdaten)", 15), s("s2", "Netze (Testdaten)", 4)];
const handlers = `window.__HANDLERS = { home: () => ({ subjects: ${JSON.stringify(subjects)}, daily_goal: 20, today: 3, streak_days: 2, next_action: "study", next_subject: "Mathe (Testdaten)", next_subject_id: "s1", next_count: 19 }) };`;
const page = await t.page({ handlers });
// Ohne Verlauf: Weiterlernen beim Fach mit den meisten fälligen Karten
await page.goto(`${t.base}/#heute`);
await page.waitForSelector("#hero-go");
assert.equal((await page.textContent("#hero-go")).trim(), "Weiterlernen");
assert.equal(await page.locator("#recent").count(), 0, "ohne Verlauf keine Liste");
// Das Fach „Netze“ lernen, dann zurück: Weiterlernen führt wieder dorthin
await page.goto(`${t.base}/#lernen`);
await page.evaluate(() => window.__CALLS.length = 0);
await page.click("text=Netze (Testdaten)");
await page.waitForSelector(".lesson-card, #card, main");
await page.goto(`${t.base}/#heute`);
await page.waitForSelector("#hero-go");
assert.match(await page.textContent("section.hero h2"), /Weiter in „Netze \(Testdaten\)“/);
assert.match(await page.textContent("#recent"), /Netze \(Testdaten\)/);
// Die auffälligste Aktion: der Hero-Knopf ist der einzige große Primärknopf
assert.equal(await page.locator("button.primary.big").count(), 1);
await page.screenshot({ path: `${out}/startseite.png`, fullPage: true });
await page.evaluate(() => window.__CALLS.length = 0);
await page.click("#hero-go");
await page.waitForFunction(() => window.__CALLS.some((c) => c[0] === "study_queue" && c[1].subjectId === "s2"));
// Gespeicherter Eintrag eines gelöschten Fachs wird ignoriert
await page.evaluate(() => localStorage.setItem("lb.recent", JSON.stringify([{ kind: "lesson", subjectId: "weg", name: "Weg", at: 1 }])));
await page.goto(`${t.base}/#heute`);
await page.reload();
await page.waitForSelector("#hero-go");
assert.equal(await page.locator("#recent").count(), 0);
// Neue Nutzer: klarer Einstieg statt Weiterlernen
const neu = await t.page({ handlers: `window.__HANDLERS = { home: () => ({ subjects: [], daily_goal: 20, today: 0, streak_days: 0, next_action: "import", next_subject: null, next_subject_id: null, next_count: 0 }) };` });
await neu.goto(`${t.base}/#heute`);
await neu.waitForSelector("#hero-go");
assert.match(await neu.textContent("section.hero h2"), /Willkommen/);
assert.equal((await neu.textContent("#hero-go")).trim(), "Material hinzufügen");
assert.equal(await neu.locator("text=Los geht’s").count(), 1);
await neu.screenshot({ path: `${out}/startseite-neu.png`, fullPage: true });
assert.deepEqual(t.errors, [], "Konsolenfehler");
await t.close();
console.log("Startseite ok");
