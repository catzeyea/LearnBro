// Karten erzeugen mit Anzahl, Schwierigkeit, Kartentyp, mehreren Materialien und KI nur für diesen Lauf.
import assert from "node:assert/strict";
import { start } from "./harness.mjs";

const out = process.argv[2] ?? "/tmp/shots";
const t = await start();
const noCards = `window.__HANDLERS = { home: () => ({ subjects: [{ id: "s1", name: "LF7 (Testdaten)", items: 3, chunks: 50, cards: 0, due: 0, sheets: 0 }],
  today: 0, streak_days: 0, next_action: "make_cards", next_subject: "LF7 (Testdaten)", next_subject_id: "s1", next_count: 50 }), sheet_list: () => [] };`;
const page = await t.page({ handlers: noCards });
await page.goto(`${t.base}/#lernen`);
await page.waitForSelector("#gen-count");
// Beschriftungen sind sichtbar, nicht nur für Screenreader
const labels = await page.locator("section.gen .lbl").allTextContents();
for (const l of ["Woraus?", "Schwierigkeit", "Kartentyp"]) assert.ok(labels.includes(l), `Beschriftung ${l}`);
assert.ok(labels.some((l) => l.startsWith("Anzahl Karten")));
// Erklärungen wechseln mit der Auswahl
await page.selectOption("#gen-diff", "exam");
assert.match(await page.textContent("section.gen"), /Abschlussprüfung/);
await page.selectOption("#gen-type", "cloze");
assert.match(await page.textContent("section.gen"), /Satz mit Lücke/);
// mehrere Materialien
await page.selectOption("#gen-mode", "items");
await page.waitForSelector(".itemsbox label");
assert.equal(await page.isVisible("#gen-item"), false);
await page.check(".itemsbox label:has-text('Skript.pdf') input");
await page.check(".itemsbox label:has-text('LA1 Blind-Doku.pdf') input");
// Anzahl außerhalb des Bereichs wird begrenzt, KI nur für diesen Lauf
await page.fill("#gen-count", "99");
await page.click("summary:has-text('Erweitert')");
await page.selectOption("#gen-ai", "claude");
await page.waitForSelector("text=nur für diesen Lauf gewählt");
await page.screenshot({ path: `${out}/karten-optionen.png` });
await page.click("button.primary:has-text('Karten erzeugen')");
await page.waitForSelector("text=3 Karten erzeugt");
let calls = await page.evaluate(() => window.__CALLS);
assert.deepEqual(calls.find((c) => c[0] === "make_cards")[1],
  { subjectId: "s1", kind: "items", value: "", items: ["i1", "i2"], ai: "claude", count: 30, difficulty: "exam", cardType: "cloze" });
assert.deepEqual(calls.filter((c) => c[0] === "estimate_run").at(-1)[1].items, ["i1", "i2"]);
// Merken: nach dem Neuladen stehen die letzten Werte wieder da
await page.reload();
await page.waitForSelector("#gen-count");
assert.equal(await page.inputValue("#gen-count"), "30");
assert.equal(await page.inputValue("#gen-diff"), "exam");
assert.equal(await page.inputValue("#gen-type"), "cloze");
// ohne Auswahl bei „mehreren Materialien“ keine Schätzung, kein Start
await page.selectOption("#gen-mode", "items");
await page.click("button.primary:has-text('Karten erzeugen')");
await page.waitForSelector("text=mindestens ein Material");
await t.close();
assert.deepEqual(t.errors, []);
console.log("Karten-Optionen ok");
