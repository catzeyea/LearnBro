// Fortschrittsanzeige bei langen Aktionen: Drehzeichen, Schritte, Zeit, Fehlerfall.
import assert from "node:assert/strict";
import { start } from "./harness.mjs";

const out = process.argv[2] ?? "/tmp/shots";
const t = await start();
const slow = `window.__HANDLERS = {
  home: () => ({ subjects: [{ id: "s1", name: "LF7 (Testdaten)", items: 3, chunks: 50, cards: 0, due: 0, sheets: 0 }], today: 0, streak_days: 0, next_action: "make_cards", next_subject: "LF7 (Testdaten)", next_subject_id: "s1", next_count: 50 }),
  sheet_list: () => [],
  make_cards: () => new Promise((ok) => setTimeout(() => ok({ count: 3, dropped: [], fixed: 0, ids: ["n1"], model: "Ollama (gpt-oss:20b)", usage: { calls: 3, input_tokens: 1, output_tokens: 1, cloud: false, cost: null, unpriced: false } }), 1500)),
  chat_ask: () => new Promise((ok) => setTimeout(() => ok({ text: "Antwort [1]", sources: [{ n: 1, title: "Skript.pdf", pages: "S. 7" }], uncited: false }), 1200)),
  ai_test: () => new Promise((_, no) => setTimeout(() => no("Ollama nicht erreichbar"), 600)),
};`;
const page = await t.page({ handlers: slow });
await page.goto(`${t.base}/#lernen`);
await page.waitForSelector("button.primary:has-text('Karten erzeugen')");
await page.click("button.primary:has-text('Karten erzeugen')");
await page.waitForSelector(".busy .spinner");
assert.match(await page.textContent(".busy"), /Karten werden erzeugt/);
assert.equal(await page.isDisabled("button.primary:has-text('Karten erzeugen')"), true);
await page.waitForFunction(() => /[1-9] s/.test(document.querySelector(".busy .elapsed")?.textContent ?? ""));
await page.screenshot({ path: `${out}/fortschritt-karten.png` });
await page.waitForSelector("text=3 Karten erzeugt");
assert.match(await page.textContent("section.gen"), /Dauer \d+ s/);
assert.equal(await page.locator(".busy").count(), 0);

await page.waitForTimeout(1600); // die Lernen-Ansicht lädt 1,2 s nach dem Erzeugen neu
await page.goto(`${t.base}/#fragen`);
await page.fill("textarea", "Was ist ein Lastenheft?");
await page.click("button.primary:has-text('Frage stellen')");
await page.waitForSelector(".msg .busy");
await page.waitForSelector(".msg.bot:not(.wait) .atext");
assert.equal(await page.locator(".busy").count(), 0);

await page.goto(`${t.base}/#einstellungen`);
await page.click("button:has-text('KI testen')");
await page.waitForSelector(".busy");
await page.waitForSelector("text=Hat nicht geklappt: Ollama nicht erreichbar");
assert.equal(await page.locator(".busy").count(), 0);
await t.close();
assert.deepEqual(t.errors, []);
console.log("Fortschritt ok");
