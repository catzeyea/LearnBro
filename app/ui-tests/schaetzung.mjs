// Vorab-Schätzung: Textmenge, Aufrufe, Dauer (nach dem ersten Lauf), Kosten, Sperre bei zu viel Material.
import assert from "node:assert/strict";
import { start } from "./harness.mjs";

const out = process.argv[2] ?? "/tmp/shots";
const t = await start();
const base = `window.__HANDLERS = { home: () => ({ subjects: [{ id: "s1", name: "LF7 (Testdaten)", items: 3, chunks: 50, cards: 0, due: 0, sheets: 0 }],
  today: 0, streak_days: 0, next_action: "make_cards", next_subject: "LF7 (Testdaten)", next_subject_id: "s1", next_count: 50 }), sheet_list: () => [] };`;

let page = await t.page({ handlers: base });
await page.goto(`${t.base}/#lernen`);
await page.waitForSelector(".estimate");
let txt = await page.textContent(".estimate");
assert.match(txt, /42 Textstücke/);
assert.match(txt, /2–3/);
assert.match(txt, /noch keine Messung/);
assert.match(txt, /keine, die KI läuft auf deinem Rechner/);
await page.screenshot({ path: `${out}/schaetzung-lokal.png` });
// Thema: grobe Angabe, Anfrage trägt das Thema
await page.selectOption("select[aria-label=Woraus]", "topic");
await page.fill("input[aria-label=Thema]", "OPC UA");
await page.waitForFunction(() => window.__CALLS.some((c) => c[0] === "estimate_run" && c[1].value === "OPC UA"));
await page.waitForSelector("text=Größe grob geschätzt");
const calls = await page.evaluate(() => window.__CALLS.filter((c) => c[0] === "estimate_run").map((c) => c[1]));
assert.deepEqual(calls.at(-1), { subjectId: "s1", kind: "topic", value: "OPC UA", purpose: "task" });
// Lauf, danach merkt sich die Anzeige die Dauer
await page.selectOption("select[aria-label=Woraus]", "subject");
await page.click("button.primary:has-text('Karten erzeugen')");
await page.waitForSelector("text=8 Karten erzeugt");
const stored = await page.evaluate(() => Object.keys(localStorage).filter((k) => k.startsWith("lb.dauer.task.")));
assert.equal(stored.length, 1);

// Cloud mit Preis und ohne Preis
page = await t.page({ handlers: `${base} window.__EST = () => ({ chunks: 10, chars: 4000, approx_tokens: 1000, calls_min: 2, calls_max: 3, approximate: false, blocker: null, model: "Claude (claude-test)", local: false, ready: true, problem: null, cloud_allowed: true, input_cost: [0.006, 0.009, "EUR"] });` });
await page.goto(`${t.base}/#lernen`);
await page.waitForSelector("text=Eingabe ca.");
assert.match(await page.textContent(".estimate"), /0,0060 EUR bis 0,0090 EUR/);
page = await t.page({ handlers: `${base} window.__EST = () => ({ chunks: 10, chars: 4000, approx_tokens: 1000, calls_min: 2, calls_max: 3, approximate: false, blocker: null, model: "Claude (claude-test)", local: false, ready: true, problem: null, cloud_allowed: true, input_cost: null });` });
await page.goto(`${t.base}/#lernen`);
await page.waitForSelector("text=kein Preis für dieses Modell");

// zu viel Material: Knopf gesperrt, Grund sichtbar
page = await t.page({ handlers: `${base} window.__EST = () => ({ chunks: 0, chars: 0, approx_tokens: 0, calls_min: 2, calls_max: 3, approximate: false, blocker: "zu viel Material auf einmal (40000 Zeichen, Limit 24000) – eingrenzen", model: "Ollama (gpt-oss:20b)", local: true, ready: true, problem: null, cloud_allowed: false, input_cost: null });` });
await page.goto(`${t.base}/#lernen`);
await page.waitForSelector("text=So geht es nicht: zu viel Material");
assert.equal(await page.isDisabled("button.primary:has-text('Karten erzeugen')"), true);
await page.screenshot({ path: `${out}/schaetzung-gesperrt.png` });
await t.close();
assert.deepEqual(t.errors, []);
console.log("Schätzung ok");
