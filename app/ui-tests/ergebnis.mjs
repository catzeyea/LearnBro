// Ergebnisansicht: neue Karten prüfen, einzeln verwerfen, alle rückgängig, Verbrauch und Kosten.
import assert from "node:assert/strict";
import { start } from "./harness.mjs";

const out = process.argv[2] ?? "/tmp/shots";
const t = await start();
const noCards = `window.__HANDLERS = { home: () => ({ subjects: [{ id: "s1", name: "LF7 (Testdaten)", items: 3, chunks: 50, cards: 0, due: 0, sheets: 0 }],
  today: 0, streak_days: 0, next_action: "make_cards", next_subject: "LF7 (Testdaten)", next_subject_id: "s1", next_count: 50 }), sheet_list: () => [] };`;
const calls = (page) => page.evaluate(() => window.__CALLS);

let page = await t.page({ handlers: noCards });
await page.goto(`${t.base}/#lernen`);
await page.click("button.primary:has-text('Karten erzeugen')");
await page.waitForSelector(".result-view");
// bleibt stehen (kein automatisches Neuladen der Seite)
await page.waitForTimeout(1800);
assert.equal(await page.locator(".result-view").count(), 1);
const txt = await page.textContent(".result-view");
assert.match(txt, /3 Karten erzeugt/);
assert.match(txt, /KI: Ollama \(gpt-oss:20b\) \(lokal\)/);
assert.match(txt, /3 Aufrufe/);
assert.match(txt, /keine Kosten/);
assert.match(txt, /einer vorhandenen zu ähnlich/);
assert.match(txt, /Verworfen \(1\)/);
await page.waitForSelector("ul.newcards li");
assert.equal(await page.locator("ul.newcards li").count(), 3);
assert.match(await page.textContent("ul.newcards li"), /Quelle: Skript\.pdf, S\. 7/);
await page.screenshot({ path: `${out}/ergebnis-karten.png` });
// eine Karte verwerfen
await page.click("ul.newcards li:first-child button:has-text('Verwerfen')");
await page.waitForFunction(() => document.querySelectorAll("ul.newcards li").length === 2);
let c = await calls(page);
assert.deepEqual(c.filter((x) => x[0] === "cards_discard")[0][1], { ids: ["n1"] });
// alle rückgängig: erst Rückfrage, dann Löschen
await page.click("button:has-text('Alle 2 neuen Karten rückgängig machen')");
await page.waitForSelector("text=Wirklich alle 2 neuen Karten entfernen?");
await page.click("button:has-text('Ja, entfernen')");
await page.waitForSelector("text=2 Karten entfernt.");
c = await calls(page);
assert.deepEqual(c.filter((x) => x[0] === "cards_discard")[1][1], { ids: ["n2", "n3"] });
assert.equal(await page.isDisabled("button:has-text('Jetzt lernen')"), true);

// Rückfrage abbrechen löscht nichts
page = await t.page({ handlers: noCards });
await page.goto(`${t.base}/#lernen`);
await page.click("button.primary:has-text('Karten erzeugen')");
await page.waitForSelector("ul.newcards li");
await page.click("button:has-text('rückgängig machen')");
await page.click("button:has-text('Abbrechen')");
assert.equal((await calls(page)).filter((x) => x[0] === "cards_discard").length, 0);

// Cloud mit Kosten
page = await t.page({ handlers: `${noCards} window.__USAGE = { calls: 3, input_tokens: 12000, output_tokens: 2000, cloud: true, cost: [0.0123, "EUR"], unpriced: false };` });
await page.goto(`${t.base}/#lernen`);
await page.click("button.primary:has-text('Karten erzeugen')");
await page.waitForSelector(".result-view");
assert.match(await page.textContent(".result-view"), /Kosten ca\. 0,0123 EUR/);
// Cloud ohne Preis
page = await t.page({ handlers: `${noCards} window.__USAGE = { calls: 3, input_tokens: 12000, output_tokens: 2000, cloud: true, cost: null, unpriced: true };` });
await page.goto(`${t.base}/#lernen`);
await page.click("button.primary:has-text('Karten erzeugen')");
await page.waitForSelector(".result-view");
assert.match(await page.textContent(".result-view"), /kein Preis hinterlegt/);

// Lernzettel: rückgängig
page = await t.page({ handlers: noCards });
await page.goto(`${t.base}/#lernzettel`);
await page.click("button.primary:has-text('Lernzettel erzeugen')");
await page.waitForSelector(".result-view");
await page.click("button:has-text('Lernzettel rückgängig machen')");
await page.click("button:has-text('Ja, entfernen')");
await page.waitForSelector("text=Lernzettel entfernt.");
assert.deepEqual((await calls(page)).find((x) => x[0] === "sheet_discard")[1], { id: "h2" });
await page.screenshot({ path: `${out}/ergebnis-lernzettel.png` });
await t.close();
assert.deepEqual(t.errors, []);
console.log("Ergebnisansicht ok");
