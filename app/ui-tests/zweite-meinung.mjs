import assert from "node:assert/strict";
import { start } from "./harness.mjs";

// Zweite Meinung (#137): zwei Antworten nebeneinander, Rückmeldung, Prüfung eines Lernzettels. Testdaten.
const out = process.argv[2] ?? "/tmp/shots";
const t = await start();
const page = await t.page();
await page.goto(`${t.base}/#fragen`);
await page.waitForSelector("textarea");
await page.fill("textarea", "Lastenheft oder Pflichtenheft?");
await page.click("text=Frage stellen");
await page.waitForSelector(".second-btn");
await page.click(".second-btn");
await page.waitForSelector(".opinion-side");
assert.equal(await page.locator(".opinion-side").count(), 2);
assert.equal(await page.locator(".opinion .differs").count(), 2, "abweichende Sätze markiert");
assert.match(await page.textContent(".opinion"), /Lokal/);
assert.match(await page.textContent(".opinion"), /Cloud/);
assert.match(await page.textContent(".second"), /gingen Frage und passende Textstellen an die Cloud-KI/);
await page.screenshot({ path: `${out}/zweite-meinung.png` });
const asked = await page.evaluate(() => window.__CALLS.filter((c) => c[0] === "chat_ask").map((c) => c[1].ai));
assert.deepEqual(asked, [null, "claude"], "zweite Anfrage geht an die andere KI");
// vier Rückmeldungen stehen noch ohne Empfehlung, die fünfte zeigt sie
for (let i = 0; i < 5; i++) {
  if (i > 0) { await page.click(".second-btn"); await page.waitForSelector(".vote-a"); }
  await page.click(".vote-a");
  await page.waitForSelector(".opinion-verdict p");
  if (i < 4) assert.equal(await page.locator(".opinion-reco").count(), 0);
}
assert.match(await page.textContent(".opinion-reco"), /mindestens so gut/);
const vote = await page.evaluate(() => window.__CALLS.filter((c) => c[0] === "opinion_feedback").pop()[1]);
assert.equal(vote.better, "a");
assert.equal(vote.modelB, "Claude (claude-test)");

// Lernzettel prüfen lassen
await page.goto(`${t.base}/#lernzettel`);
await page.waitForSelector("article.sheet");
await page.click(".review-btn");
await page.waitForSelector(".review h3");
assert.match(await page.textContent(".review"), /Prüfung durch Claude/);
assert.match(await page.textContent(".review"), /steht nicht in den Quellen/);
assert.match(await page.textContent(".review"), /nichts geändert/);
await page.screenshot({ path: `${out}/zweite-meinung-pruefung.png` });
await t.close();
assert.deepEqual(t.errors, []);
console.log("Zweite Meinung ok");
