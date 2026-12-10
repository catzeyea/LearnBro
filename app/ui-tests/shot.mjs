// Screenshots der Startseite in mehreren Zuständen.
// Aufruf: NODE_PATH=(npm root -g) node app/ui-tests/shot.mjs <ausgabeordner>
import { start } from "./harness.mjs";

const out = process.argv[2] ?? "/tmp/shots";
const t = await start();
for (const [scenario, theme, width] of [
  ["leer", "light", 1000], ["lernen", "light", 1000], ["lernen", "dark", 1000],
  ["fertig", "light", 1000], ["lernen", "light", 420],
]) {
  const page = await t.page({ scenario, theme, width });
  await page.goto(`${t.base}/#heute`);
  await page.waitForSelector(".hero");
  await page.screenshot({ path: `${out}/heute-${scenario}-${theme}-${width}.png` });
  await page.close();
}
await t.close();
if (t.errors.length) { console.error(t.errors); process.exit(1); }
