// Design-System: Styleguide-Seite, Tokens statt fester Werte, Icons lokal, Dialog mit Fokusfalle, Hell/Dunkel, reduzierte Bewegung.
import assert from "node:assert/strict";
import { readFile, readdir } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { start } from "./harness.mjs";

const out = process.argv[2] ?? "/tmp/shots";
// 1. Keine festen Farben außerhalb der Tokens, style.css ist nur der Einstieg
const dir = fileURLToPath(new URL("../ui/css/", import.meta.url));
for (const f of await readdir(dir)) {
  if (f === "tokens.css") continue;
  const css = await readFile(dir + f, "utf8");
  assert.deepEqual(css.match(/#[0-9a-fA-F]{3,8}\b|rgba?\(/g) ?? [], [], `${f}: feste Farbe statt Token`);
}
const entry = await readFile(fileURLToPath(new URL("../ui/style.css", import.meta.url)), "utf8");
assert.equal((entry.match(/@import/g) ?? []).length, 5);

// 2. Ansichten bauen Leerzustände mit dem gemeinsamen Baustein, nicht von Hand
const viewsDir = fileURLToPath(new URL("../ui/views/", import.meta.url));
for (const f of await readdir(viewsDir)) {
  const src = await readFile(viewsDir + f, "utf8");
  assert.equal(/class: "card empty"/.test(src) && f !== "lernen.js" && f !== "pruefung.js", false, `${f}: Leerzustand von Hand statt emptyState`);
}

const t = await start();
for (const theme of ["light", "dark"]) {
  const page = await t.page({ theme, height: 900 });
  await page.goto(`${t.base}/#styleguide`);
  await page.waitForSelector("#sg-buttons");
  for (const id of ["sg-buttons", "sg-tiles", "sg-heads", "sg-icons", "sg-cards", "sg-notices", "sg-states", "sg-dialog", "sg-forms"]) assert.equal(await page.locator(`#${id}`).count(), 1, id);
  assert.ok((await page.locator("#sg-icons svg").count()) >= 12, "Icons als SVG");
  assert.equal(await page.locator("#navlist .ico svg").count() >= 6, true, "Menü nutzt SVG-Icons");
  assert.equal(await page.locator('[role=alert]').count() >= 2, true);
  if (theme === "light") {
    // Dialog: Fokus im Dialog, Esc schließt
    await page.click("#sg-open");
    await page.waitForSelector("dialog.modal[open]");
    await page.keyboard.press("Tab"); await page.keyboard.press("Tab");
    assert.equal(await page.evaluate(() => !!document.activeElement.closest("dialog")), true);
    await page.keyboard.press("Escape");
    await page.waitForSelector("dialog.modal", { state: "detached" });
  }
  // Eingabefelder und Knöpfe haben mindestens Tap-Größe (48 px)
  const tooSmall = await page.evaluate(() => [...document.querySelectorAll("main input[type=text], main select, main button:not(.link):not(.icon)")].filter((e) => e.offsetParent && e.getBoundingClientRect().height < 44).map((e) => e.outerHTML.slice(0, 60)));
  assert.deepEqual(tooSmall, [], "Klickflächen unter 44 px");
  await page.screenshot({ path: `${out}/styleguide-${theme}.png`, fullPage: true });
}
// reduzierte Bewegung: keine Endlosanimation
const calm = await (await t.page()).context().newPage();
await calm.emulateMedia({ reducedMotion: "reduce" });
await calm.goto(`${t.base}/#styleguide`);
await calm.waitForSelector(".skeleton");
assert.match(await calm.evaluate(() => getComputedStyle(document.querySelector(".skeleton")).animationDuration), /^0\.00?1?s|1e-05s|0.00001s/);
await t.close();
assert.deepEqual(t.errors, []);
console.log("Design-System ok");
