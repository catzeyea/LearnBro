// Anzeige der aktiven KI: Menü-Chip, Zeile im Erzeugen-Panel, Cloud-Freigabe, nicht eingerichtet.
import assert from "node:assert/strict";
import { start } from "./harness.mjs";

const out = process.argv[2] ?? "/tmp/shots";
const t = await start();
const noCards = `window.__HANDLERS = { home: () => ({ subjects: [{ id: "s1", name: "LF7 (Testdaten)", items: 3, chunks: 50, cards: 0, due: 0, sheets: 0 }],
  today: 0, streak_days: 0, next_action: "make_cards", next_subject: "LF7 (Testdaten)", next_subject_id: "s1", next_count: 50 }), sheet_list: () => [] };`;

// lokal
let page = await t.page({ handlers: noCards });
await page.goto(`${t.base}/#lernen`);
await page.waitForSelector(".aichip.local");
assert.match(await page.textContent(".aichip"), /Ollama \(gpt-oss:20b\).*lokal/);
await page.waitForSelector(".ai-line .chip.local");
assert.match(await page.textContent(".ai-line"), /Verwendet: Ollama \(gpt-oss:20b\)/);
await page.screenshot({ path: `${out}/ki-anzeige-lokal.png` });

// Cloud ohne Freigabe: Warnung mit Knopf, danach weg
page = await t.page({ handlers: `window.__PROV = "claude"; ${noCards}` });
await page.goto(`${t.base}/#lernen`);
await page.waitForSelector(".aichip.cloud");
await page.waitForSelector(".ai-line .chip.cloud");
assert.match(await page.textContent(".ai-line"), /nicht erlaubt/);
await page.screenshot({ path: `${out}/ki-anzeige-cloud.png` });
await page.click("text=Cloud-KI für dieses Fach erlauben");
await page.waitForFunction(() => !document.querySelector(".ai-line")?.textContent.includes("nicht erlaubt"));
assert.match(await page.textContent(".ai-line"), /Textausschnitte/);

// nicht eingerichtet
page = await t.page({ handlers: `window.__AI_READY = false; ${noCards}` });
await page.goto(`${t.base}/#lernen`);
await page.waitForSelector(".aichip.off");
await page.waitForSelector(".ai-line .chip.off");
assert.match(await page.textContent(".ai-line"), /kein Modell gewählt/);
await page.click(".ai-line button.link");
await page.waitForSelector("h1:has-text('Einstellungen')");

// Wechsel in den Einstellungen aktualisiert den Chip
page = await t.page({ handlers: noCards });
await page.goto(`${t.base}/#einstellungen`);
await page.waitForSelector(".aichip.local");
await page.click(".prov[data-provider=claude] button:has-text('Als Standard verwenden')");
await page.waitForSelector(".aichip.cloud");
await t.close();
assert.deepEqual(t.errors, []);
console.log("KI-Anzeige ok");
