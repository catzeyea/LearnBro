// Klickt eine Lernsitzung durch und prüft die Aufrufe an den Kern.
import assert from "node:assert/strict";
import { start } from "./harness.mjs";

const out = process.argv[2] ?? "/tmp/shots";
const t = await start();
const page = await t.page();
await page.goto(`${t.base}/#lernen`);
await page.waitForSelector(".pick");
await page.screenshot({ path: `${out}/lernen-auswahl.png` });
await page.click(".pick >> nth=0");
await page.waitForSelector("#reveal");
await page.screenshot({ path: `${out}/lernen-frage.png` });
await page.keyboard.press("Space");
await page.waitForSelector(".rate .primary");
await page.screenshot({ path: `${out}/lernen-antwort.png` });
await page.keyboard.press("3");
await page.waitForSelector("#reveal");
// Fehlklick: Z nimmt die Bewertung zurück, die Karte kommt noch einmal
await page.keyboard.press("z");
await page.waitForSelector("text=Karte 1 von 2");
await page.keyboard.press("Space");
await page.keyboard.press("3");
await page.waitForSelector("#reveal");
// Karte bearbeiten
await page.keyboard.press("e");
await page.fill("#edit-front", "Neue Frage?");
await page.click("#edit-save");
await page.waitForSelector("text=Neue Frage?");
// Tastaturhilfe
await page.keyboard.press("?");
await page.waitForSelector("dialog#keyhelp[open]");
await page.keyboard.press("Escape");
await page.waitForSelector("dialog#keyhelp", { state: "detached" });
// Eingabe-Modus
await page.check("#typemode");
await page.fill("#typed", "Die Anforderungen des Auftraggebers.");
await page.keyboard.press("Tab");
await page.click("#reveal");
await page.waitForSelector("#typed-out");
await page.click("text=Diese Karte ist fehlerhaft");
await page.fill("#reason", "Antwort falsch");
await page.click("text=Melden");
await page.waitForSelector("text=Geschafft");
await page.screenshot({ path: `${out}/lernen-fertig.png` });
assert.match(await page.textContent("#weak"), /Skript\.pdf/);
await page.waitForSelector("#again");
assert.match(await page.textContent("#today"), /Heute gelernt: 5/);
const calls = await page.evaluate(() => window.__CALLS.map(([c, a]) => [c, a]));
const names = calls.map((c) => c[0]);
assert.ok(names.includes("study_answer") && names.includes("study_report") && names.includes("study_undo") && names.includes("card_edit"));
assert.deepEqual(calls.find((c) => c[0] === "study_answer")[1], { cardId: "c1", button: 3 });
assert.equal(calls.find((c) => c[0] === "study_undo")[1].cardId, "c1");
assert.deepEqual(calls.find((c) => c[0] === "card_edit")[1], { cardId: "c2", front: "Neue Frage?", back: "Die Anforderungen des Auftraggebers." });
assert.deepEqual(calls.find((c) => c[0] === "study_report")[1], { cardId: "c2", reason: "Antwort falsch" });
await t.close();
assert.deepEqual(t.errors, []);
console.log("Lernen-Ablauf ok");
