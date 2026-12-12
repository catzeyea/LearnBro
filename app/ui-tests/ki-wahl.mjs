// KI-Wahl bei jeder Aktion: Segment am Fach-Chat, Wert wird als `ai` weitergereicht, als Standard speichern, Schnellumschalter im Menü.
import assert from "node:assert/strict";
import { start } from "./harness.mjs";

const out = process.argv[2] ?? "/tmp/shots";
const t = await start();
const page = await t.page();
await page.goto(`${t.base}/#fragen`);
await page.waitForSelector(".kiwahl button[data-group=local]");
// Standard: kein ai-Wert
await page.fill("textarea[aria-label=Frage]", "Was ist ein Lastenheft?");
await page.click("text=Frage stellen");
await page.waitForSelector(".msg.bot .atext");
let calls = await page.evaluate(() => window.__CALLS);
assert.equal(calls.find((c) => c[0] === "chat_ask")[1].ai, null);
// Claude wählen: wird weitergereicht, Hinweis zu Cloud, merken
await page.click(".kiwahl button[data-group=claude]");
await page.waitForSelector(".kiwahl .chip");
await page.check("#kiwahl-save-chat");
await page.waitForFunction(() => window.__CALLS.some((c) => c[0] === "ai_set_task"));
assert.deepEqual((await page.evaluate(() => window.__CALLS)).find((c) => c[0] === "ai_set_task")[1], { purpose: "chat", provider: "claude" });
await page.screenshot({ path: `${out}/ki-wahl.png` });
await page.fill("textarea[aria-label=Frage]", "Noch eine Frage");
await page.click("text=Frage stellen");
await page.waitForFunction(() => window.__CALLS.filter((c) => c[0] === "chat_ask").length === 2);
calls = await page.evaluate(() => window.__CALLS);
assert.equal(calls.filter((c) => c[0] === "chat_ask")[1][1].ai, "claude");
// Nicht eingerichteter Anbieter ist gekennzeichnet
assert.match(await page.textContent(".kiwahl button[data-group=other]"), /nicht eingerichtet/);
// Letzte Wahl bleibt nach dem Neuladen
await page.reload();
await page.waitForSelector(".kiwahl button[data-group=claude][aria-pressed=true]");
// Schnellumschalter im Menü
await page.click("button.aichip");
await page.waitForSelector("#aipop:not([hidden])");
await page.click("#aipop button[data-provider=claude]");
await page.waitForFunction(() => window.__CALLS.some((c) => c[0] === "ai_set_provider" && c[1].id === "claude"));
await page.waitForSelector(".aichip.cloud");
await page.screenshot({ path: `${out}/ki-chip.png` });
await t.close();
assert.deepEqual(t.errors, []);
console.log("KI-Wahl ok");
