// Responsive, Hell/Dunkel (mit Kontrastprüfung), Tastatur (Skip-Link, Fokus, Befehlspalette) und Screenshots aller Hauptseiten.
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { start } from "./harness.mjs";

const out = process.argv[2] ?? "/tmp/shots";
// 1. Kontrast WCAG 2.1 AA (>= 4.5) der Token-Paare, aus style.css gelesen
const css = await readFile(fileURLToPath(new URL("../ui/css/tokens.css", import.meta.url)), "utf8");
const vars = (block) => Object.fromEntries([...block.matchAll(/--([\w-]+):\s*#([0-9a-f]{6}|[0-9a-f]{3})\b/gi)].map((m) => [m[1], "#" + (m[2].length === 3 ? [...m[2]].map((c) => c + c).join("") : m[2])]));
const light = vars(css.match(/:root \{([^}]*)\}/)[1]);
const dark = vars(css.match(/:root\[data-theme="dark"\] \{([^}]*)\}/)[1]);
const lum = (hex) => { const c = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255).map((v) => (v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4)); return 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]; };
const ratio = (a, b) => { const [x, y] = [lum(a), lum(b)].sort((p, q) => q - p); return (x + 0.05) / (y + 0.05); };
for (const [name, T] of [["hell", light], ["dunkel", dark]]) {
  for (const [fg, bg] of [["text", "bg"], ["text", "panel"], ["muted", "bg"], ["muted", "panel"], ["muted", "accent-soft"], ["accent-text", "accent"], ["accent", "panel"], ["good", "panel"], ["warn", "panel"], ["bad", "panel"], ["accent", "accent-soft"]]) {
    assert.ok(ratio(T[fg], T[bg]) >= 4.5, `${name}: ${fg} auf ${bg} hat Kontrast ${ratio(T[fg], T[bg]).toFixed(2)}`);
  }
}

const t = await start();
// 2. Alle Hauptseiten in Hell und Dunkel, schmal und breit: Screenshot, kein waagerechtes Scrollen
const pages = ["heute", "lernen", "material", "lernzettel", "pruefung", "fragen", "hilfe", "einstellungen"];
for (const theme of ["light", "dark"]) {
  for (const width of [1000, 360]) {
    const page = await t.page({ theme, width, height: 800 });
    for (const p of pages) {
      await page.goto(`${t.base}/#${p}`);
      await page.waitForSelector("main h1");
      await page.waitForTimeout(150);
      const over = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
      assert.ok(over <= 1, `${p} ${theme} ${width}px: ${over}px zu breit`);
      await page.screenshot({ path: `${out}/seite-${p}-${theme}-${width}.png` });
    }
    await page.close();
  }
}
// 3. Menü klappt bei schmalen Fenstern ein
const narrow = await t.page({ width: 360 });
await narrow.goto(`${t.base}/#heute`);
await narrow.waitForSelector("#navtoggle");
// Schmal: Hauptnavigation als Leiste unten, „Menü“ öffnet KI-Anzeige und Darstellungsschalter
assert.equal(await narrow.isVisible("#navlist"), true);
assert.equal(await narrow.evaluate(() => { const r = document.getElementById("navlist").getBoundingClientRect(); return Math.round(r.bottom) === innerHeight; }), true, "Leiste sitzt unten");
assert.equal(await narrow.isVisible("#themebtn"), false);
await narrow.click("#navtoggle");
assert.equal(await narrow.isVisible("#themebtn"), true);
await narrow.click("#nav-arbeiten");
await narrow.waitForSelector("h1:has-text('Arbeiten')");
assert.equal(await narrow.isVisible("#themebtn"), false);
// 4. Hell/Dunkel-Schalter überstimmt die Systemeinstellung und bleibt gemerkt
const page = await t.page({ theme: "light" });
await page.goto(`${t.base}/#heute`);
await page.waitForSelector("#themebtn");
const bg = () => page.evaluate(() => getComputedStyle(document.body).backgroundColor);
const lightBg = await bg();
await page.click("#themebtn"); // hell erzwingen
await page.click("#themebtn"); // dunkel
assert.equal(await page.getAttribute("html", "data-theme"), "dark");
assert.notEqual(await bg(), lightBg);
await page.reload();
assert.equal(await page.getAttribute("html", "data-theme"), "dark");
// 5. Tastatur: Skip-Link, sichtbarer Fokus, Fokus nach Seitenwechsel im Inhalt
assert.equal(await page.evaluate(() => document.querySelector("a[href], button, input, select, textarea").className), "skip");
await page.focus(".skip");
assert.equal(await page.evaluate(() => document.activeElement.className), "skip");
await page.keyboard.press("Enter");
await page.click("#nav-hilfe");
await page.waitForSelector("h1:has-text('Hilfe')");
assert.equal(await page.evaluate(() => document.activeElement.id), "view");
// 6. Befehlspalette
await page.keyboard.press("Control+k");
await page.waitForSelector("dialog#palette[open]");
assert.equal(await page.evaluate(() => document.activeElement.getAttribute("role")), "combobox");
await page.keyboard.type("frage");
await page.keyboard.press("Enter");
await page.waitForSelector("h1:has-text('Fragen stellen')");
await page.keyboard.press("Control+k");
await page.keyboard.type("lernzettel: lf7");
await page.keyboard.press("Enter");
await page.waitForSelector("h1:has-text('Lernzettel')");
await page.keyboard.press("Control+k");
await page.keyboard.press("Escape");
await page.waitForSelector("dialog#palette", { state: "detached" });
await t.close();
assert.deepEqual(t.errors, []);
console.log("Bedienung ok");
