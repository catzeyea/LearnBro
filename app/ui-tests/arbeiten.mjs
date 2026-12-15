// Arbeiten: Leerzustand, anlegen mit Datum und Themen, Countdown, Reihenfolge nach Datum, Filter, bearbeiten, löschen.
import assert from "node:assert/strict";
import { start } from "./harness.mjs";

const out = process.argv[2] ?? "/tmp/shots";
const t = await start();
const page = await t.page();
await page.goto(`${t.base}/#arbeiten`);
await page.waitForSelector("text=Noch keine Arbeit");
await page.screenshot({ path: `${out}/arbeiten-leer.png` });
// Titel fehlt → verständliche Meldung
await page.click("#anew");
await page.click("#asave");
await page.waitForSelector("text=Bitte einen Titel eingeben");
// Anlegen
await page.fill("#a-title", "Klassenarbeit 2");
await page.fill("#a-date", "2026-12-19");
await page.fill("#a-topics", "Netzwerke, TCP\nOSI-Modell");
await page.fill("#a-notes", "Taschenrechner erlaubt");
await page.click("#asave");
await page.waitForSelector(".arbeit:has-text('Klassenarbeit 2')");
assert.match(await page.textContent(".arbeit"), /in 7 Tagen/);
assert.equal(await page.locator(".arbeit .chip").count(), 3);
// Zweite Arbeit mit früherem Datum steht oben, eine ohne Datum zuletzt
await page.click("#anew");
await page.fill("#a-title", "Test Mathe");
await page.selectOption("#a-kind", "test");
await page.selectOption("#a-subj", "s2");
await page.fill("#a-date", "2026-12-14");
await page.click("#asave");
await page.click("#anew");
await page.fill("#a-title", "Irgendwann");
await page.click("#asave");
await page.waitForSelector(".arbeit:has-text('Irgendwann')");
const titles = await page.locator(".arbeit h2").allTextContents();
assert.deepEqual(titles, ["Test Mathe", "Klassenarbeit 2", "Irgendwann"]);
await page.screenshot({ path: `${out}/arbeiten-liste.png`, fullPage: true });
// Filter nach Fach
await page.selectOption("#af", "s2");
await page.waitForFunction(() => document.querySelectorAll(".arbeit").length === 1);
await page.selectOption("#af", "");
// Bearbeiten und Löschen mit Bestätigung
await page.click(".arbeit:has-text('Klassenarbeit 2') button:has-text('Bearbeiten')");
await page.fill("#a-title", "Klassenarbeit 2b");
await page.click("#asave");
await page.waitForSelector(".arbeit:has-text('Klassenarbeit 2b')");
await page.click(".arbeit:has-text('Irgendwann') button:has-text('Löschen')");
await page.click("#adel");
await page.waitForFunction(() => document.querySelectorAll(".arbeit").length === 2);
const calls = await page.evaluate(() => window.__CALLS.filter((c) => c[0] === "assessment_create").map((c) => c[1].input));
const k2 = calls.find((c) => c.title === "Klassenarbeit 2");
assert.deepEqual(k2.topics, ["Netzwerke", "TCP", "OSI-Modell"]);
assert.equal(k2.due_date, "2026-12-19");
// #130: Themen abhaken, Lernplan, Erzeugen mit vorbelegtem Thema, Ergebnis eintragen
await page.click(".arbeit:has-text('Klassenarbeit 2b') .chip:has-text('TCP') input");
await page.waitForSelector(".arbeit:has-text('Klassenarbeit 2b'):has-text('1 von 3 Themen erledigt')");
await page.click(".arbeit:has-text('Klassenarbeit 2b') .plan-btn");
await page.waitForSelector(".plan .planlist li");
const planText = await page.textContent(".plan");
assert.match(planText, /Heute: Netzwerke/);
assert.ok(!planText.includes("TCP"), "abgehaktes Thema steht nicht im Plan");
assert.match(planText, /Schätzung/);
await page.click(".arbeit:has-text('Klassenarbeit 2b') .gen-btn");
await page.click(".gen-cards");
await page.waitForSelector("#gen-topic");
assert.equal(await page.inputValue("#gen-topic"), "Netzwerke");
assert.equal(await page.inputValue("#gen-mode"), "topic");
await page.click(".arbeit:has-text('Klassenarbeit 2b') .res-btn");
await page.fill("#r-grade", "2");
await page.fill("#r-notes", "OSI war schwer");
await page.click("#r-save");
await page.waitForSelector("[data-grade]:has-text('Ergebnis: 2 · OSI war schwer')");
// #141: Ampel mit Symbol und Text, Erklärung per Klick, „Dazu üben“ belegt das Thema vor
await page.waitForSelector(".arbeit:has-text('Klassenarbeit 2b') .light");
const lightTexts = await page.locator(".arbeit:has-text('Klassenarbeit 2b') .light").allTextContents();
assert.match(lightTexts[0], /✖ Netzwerke: Unsicher/);
assert.match(lightTexts[1], /▲ TCP: Teils sicher/);
assert.equal(await page.isVisible(".arbeit:has-text('Klassenarbeit 2b') .light-why"), false);
await page.click(".arbeit:has-text('Klassenarbeit 2b') .light[data-topic=Netzwerke]");
assert.match(await page.textContent(".arbeit:has-text('Klassenarbeit 2b') .light-why:not([hidden])"), /5 von 10 Antworten waren falsch/);
assert.equal(await page.getAttribute(".light[data-topic=Netzwerke]", "aria-expanded"), "true");
await page.click(".arbeit:has-text('Klassenarbeit 2b') li:has-text('OSI-Modell') .practice");
await page.click(".gen-cards");
await page.waitForSelector("#gen-topic");
assert.equal(await page.inputValue("#gen-topic"), "OSI-Modell");
await page.screenshot({ path: `${out}/arbeiten-ampel.png`, fullPage: true });
// #129: KI-Themensuche
await page.click(".arbeit:has-text('Klassenarbeit 2b') .spots-btn");
await page.waitForSelector("text=Noch keine Suche");
await page.click(".spot-go");
await page.waitForSelector(".spot:has-text('TCP')");
assert.match(await page.textContent(".spotgroup.must"), /Quelle: Skript\.pdf, S\. 3/);
assert.match(await page.textContent(".spotgroup.gaps"), /OSI-Modell/);
await page.click(".spot:has-text('TCP') input");
await page.click(".spot:has-text('TCP') .more");
await page.waitForSelector(".spot:has-text('TCP')");
const spotCalls = await page.evaluate(() => window.__CALLS.filter((c) => c[0] === "topic_search" || c[0] === "topic_hit_done"));
assert.equal(spotCalls.filter((c) => c[0] === "topic_search").length, 2);
assert.equal(spotCalls.find((c) => c[0] === "topic_search" && c[1].topic)[1].topic, "TCP");
assert.equal(spotCalls.find((c) => c[0] === "topic_hit_done")[1].done, true);
await page.screenshot({ path: `${out}/arbeiten-lernstellen.png`, fullPage: true });
// #143: Foto → erkannten Text prüfen und korrigieren → als Material speichern
await page.click(".arbeit:has-text('Klassenarbeit 2b') .photo-btn");
await page.waitForSelector("#p-text");
assert.match(await page.textContent("#p-warn"), /wenig Text/);
await page.fill("#p-text", "Ohmsches Gesetz: U = R · I");
await page.fill("#p-title", "Tafelbild");
await page.click("#p-save");
await page.waitForSelector("[data-materials]:has-text('Tafelbild (Foto)')");
const saved = await page.evaluate(() => window.__CALLS.find((c) => c[0] === "photo_save")[1]);
assert.equal(saved.text, "Ohmsches Gesetz: U = R · I");
// #140: Probearbeit aus den Themen: Mix, Zeit, Punkte, danach durchspielen
await page.click(".arbeit:has-text('Klassenarbeit 2b') .gen-btn");
await page.click(".gen-probe");
await page.waitForSelector("#pr-go");
await page.fill("#pr-count", "6");
await page.fill("#pr-min", "30");
await page.fill("#pr-points", "40");
await page.uncheck("#pr-go >> xpath=//ancestor::section//input[@value='case']");
await page.click("#pr-go");
await page.waitForSelector("#pr-play");
const probeCall = await page.evaluate(() => window.__CALLS.find((c) => c[0] === "probe_make")[1]);
assert.equal(probeCall.count, 6);
assert.equal(probeCall.minutes, 30);
assert.equal(probeCall.points, 40);
assert.deepEqual(probeCall.types, ["mc", "free", "calc"]);
// Nach dem Neuladen der Liste steht die Probearbeit an der Arbeit
await page.selectOption("#af", "s2");
await page.selectOption("#af", "");
await page.waitForSelector(".arbeit:has-text('Klassenarbeit 2b') .probes li:has-text('30 Min.')");
await page.click(".arbeit:has-text('Klassenarbeit 2b') .probes .play");
await page.waitForFunction(() => location.hash === "#pruefung");
await page.waitForFunction(() => window.__CALLS.some((c) => c[0] === "exam_load" && c[1].examId === "ex1"));
await t.close();
assert.deepEqual(t.errors, []);
console.log("Arbeiten ok");
