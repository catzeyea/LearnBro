// Karten erzeugen (aus dem Lernen-Bildschirm) und Lernzettel erzeugen.
import assert from "node:assert/strict";
import { start } from "./harness.mjs";

const out = process.argv[2] ?? "/tmp/shots";
const t = await start();
// Szenario: Material ohne Karten
const noCards = `window.__HANDLERS = { home: () => ({ subjects: [{ id: "s1", name: "LF7 (Testdaten)", items: 3, chunks: 50, cards: 0, due: 0, sheets: 0 }],
  today: 0, streak_days: 0, next_action: "make_cards", next_subject: "LF7 (Testdaten)", next_subject_id: "s1", next_count: 50 }),
  sheet_list: () => [] };`;
const page = await t.page({ handlers: noCards });
await page.goto(`${t.base}/#lernen`);
await page.waitForSelector("text=Karten erzeugen >> nth=-1");
await page.screenshot({ path: `${out}/erzeugen-karten.png` });
await page.selectOption("#gen-mode", "item");
await page.click("button.primary:has-text('Karten erzeugen')");
await page.waitForSelector("text=3 Karten erzeugt");
let calls = await page.evaluate(() => window.__CALLS);
const mc = calls.find((c) => c[0] === "make_cards")[1];
assert.deepEqual(mc, { subjectId: "s1", kind: "item", value: "i1", items: null, ai: null, count: 10, difficulty: "standard", cardType: "mixed" });
// Themenwahl: Vorschläge aus dem Fach (Material-Titel) im Thema-Feld
await page.selectOption("#gen-mode", "topic");
await page.waitForFunction(() => document.querySelectorAll("#gen-topic-list option").length > 0);
const sugg = await page.$$eval("#gen-topic-list option", (o) => o.map((x) => x.value));
assert.ok(sugg.includes("Skript.pdf"), `Vorschläge: ${sugg}`);
assert.equal(await page.getAttribute("#gen-topic", "list"), "gen-topic-list");
await page.goto(`${t.base}/#lernzettel`);
await page.waitForSelector("button:has-text('Lernzettel erzeugen')");
await page.click("button.primary:has-text('Lernzettel erzeugen')");
await page.waitForSelector("text=Lernzettel mit 6 Abschnitten");
await page.screenshot({ path: `${out}/erzeugen-lernzettel.png` });
calls = await page.evaluate(() => window.__CALLS);
assert.deepEqual(calls.find((c) => c[0] === "make_sheet")[1], { subjectId: "s1", kind: "subject", value: "", items: null, ai: null, style: "standard", length: "normal" });
await t.close();
assert.deepEqual(t.errors, []);
console.log("Erzeugen-Ablauf ok");
