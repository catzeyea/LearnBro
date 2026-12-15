// Startseite: Schwachstellen-Liste mit Lernzettel-Knopf, KI-Hinweis.
import assert from "node:assert/strict";
import { start } from "./harness.mjs";

const out = process.argv[2] ?? "/tmp/shots";
const t = await start();
const page = await t.page({ handlers: `window.__HANDLERS = { ai_status: () => ({ providers: [], ready: false, problem: "kein Modell gewählt", model: null, local: null, embedder_ready: false, subjects: [], data_dir: "/x" }) };` });
await page.goto(`${t.base}/#heute`);
await page.waitForSelector("text=Hier hakt es noch");
await page.waitForSelector("section[aria-label='Erste Schritte'] >> text=KI einrichten");
await page.screenshot({ path: `${out}/heute-schwach.png`, fullPage: true });
assert.match(await page.textContent("#ai-state"), /KI nicht bereit: kein Modell gewählt/);
assert.match(await page.textContent("#hero-go"), /Weiter lernen|KI einrichten/);
await page.click("text=Lernzettel dazu");
await page.waitForSelector("text=Erledigt");
const calls = await page.evaluate(() => window.__CALLS);
assert.deepEqual(calls.find((c) => c[0] === "make_sheet")[1],
  { subjectId: "s1", kind: "item", value: "i1", style: "cheatsheet", length: "short" });
// #139: nächste Arbeit mit Countdown, heutigem Plan, sachlichem Hinweis und Tagesziel aus dem Plan
const page2 = await t.page({ handlers: `window.__NEXT = { id: "a1", title: "Klassenarbeit 2", kind_label: "Klassenarbeit", subject: "LF7", subject_id: "s1", due_date: "2026-12-19", days_left: 7, today: ["TCP", "OSI-Modell (wiederholen)"], open_topics: 5, note: "Bis zur Arbeit bleiben 7 Lerntage für 5 offene Themen." };` });
await page2.goto(`${t.base}/#heute`);
await page2.waitForSelector(".next-assessment");
assert.match(await page2.textContent("#next-countdown"), /in 7 Tagen/);
assert.match(await page2.textContent("#next-today"), /TCP, OSI-Modell \(wiederholen\)/);
assert.match(await page2.textContent("#next-note"), /7 Lerntage für 5 offene Themen/);
assert.match(await page2.textContent(".goal"), /davon \+10 aus dem Lernplan/);
// #135: mehrere Arbeiten mit Fortschritt, KI-Zustand, Hauptkarte, „Dazu üben“
assert.match(await page2.textContent(".next-assessment"), /2 von 5 Themen abgehakt/);
assert.match(await page2.textContent(".next-assessment ul.upcoming"), /Test 3.*in 20 Tagen/);
assert.match(await page2.textContent("#ai-state"), /KI bereit: Ollama/);
assert.equal(await page2.getAttribute("section.hero", "aria-label"), "Nächster Schritt");
await page2.screenshot({ path: `${out}/heute-arbeit.png`, fullPage: true });
await page2.click(".next-assessment button");
await page2.waitForFunction(() => location.hash === "#arbeiten");
// Einstellung zum Abschalten
await page2.goto(`${t.base}/#einstellungen`);
await page2.click("role=tab[name='Lernen']");
await page2.uncheck("#goal-from-plan");
await page2.waitForFunction(() => window.__CALLS.some((c) => c[0] === "settings_set_goal_from_plan" && c[1].on === false));
// Dazu üben führt zum Lernen im Fach
await page.click("button.practice");
await page.waitForFunction(() => location.hash.startsWith("#lernen"));
await t.close();
assert.deepEqual(t.errors, []);
console.log("Heute-Ablauf ok");
