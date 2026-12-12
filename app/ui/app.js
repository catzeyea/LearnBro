// Rahmen: Menü, Seitenwechsel, Fehleranzeige. Die Inhalte stehen in views/*.js.
import { call, tzOffsetSecs } from "./api.js";
import { h } from "./dom.js";
import { renderChip } from "./ai-info.js";

const PAGES = [
  { id: "heute", icon: "🏠", label: "Heute", desc: "Dein nächster Schritt und was heute fällig ist" },
  { id: "lernen", icon: "🧠", label: "Lernen", desc: "Karten wiederholen und neue Karten erzeugen" },
  { id: "material", icon: "📥", label: "Material", desc: "Dateien und Moodle-Kurse hinzufügen, prüfen was gelesen wurde" },
  { id: "lernzettel", icon: "📝", label: "Lernzettel", desc: "Zusammenfassungen deines Materials ansehen und erzeugen" },
  { id: "pruefung", icon: "🎯", label: "Prüfung üben", desc: "Eine Prüfung oder ein Übungsblatt wie im Ernstfall durchspielen" },
  { id: "fragen", icon: "💬", label: "Fragen stellen", desc: "Fragen an dein Material stellen, die Antwort nennt die Quelle" },
  { id: "hilfe", icon: "❓", label: "Hilfe", desc: "Antworten auf häufige Fragen und ein kurzer Rundgang durch die App" },
  { id: "einstellungen", icon: "⚙️", label: "Einstellungen", desc: "KI wählen, Datenschutz festlegen, Konten verwalten" },
];

const view = document.getElementById("view");
let arg = null;
let currentMod = null;
let keepArg = false;

const nav = {
  go(id, a = null) {
    arg = a;
    keepArg = true;
    if (currentId() === id) show(); else location.hash = `#${id}`;
  },
  setBadge(id, n) {
    const el = document.querySelector(`#nav-${id} .badge`);
    if (el) { el.textContent = n; el.hidden = !n; }
  },
  get arg() { return arg; },
  /** KI-Anzeige im Menü neu laden (nach Änderungen in den Einstellungen). */
  refreshAi() { return renderChip(document.getElementById("aichip"), nav); },
  /** Zähler „Heute gelernt“ im Menü. */
  async refreshToday() {
    const el = document.getElementById("today");
    try { const home = await call("home", { tzOffsetSecs: tzOffsetSecs() }); el.textContent = `Heute gelernt: ${home.today}`; }
    catch { el.textContent = ""; }
  },
};

const currentId = () => (PAGES.find((p) => `#${p.id}` === location.hash) ?? PAGES[0]).id;

function buildMenu() {
  document.getElementById("navlist").replaceChildren(...PAGES.map((p) =>
    h("li", {}, h("a", { id: `nav-${p.id}`, href: `#${p.id}`, title: p.desc },
      h("span", { class: "ico", "aria-hidden": "true" }, p.icon), p.label,
      h("span", { class: "badge", hidden: true }, "0")))));
}

async function show() {
  const id = currentId();
  for (const p of PAGES) {
    const a = document.getElementById(`nav-${p.id}`);
    if (p.id === id) a.setAttribute("aria-current", "page"); else a.removeAttribute("aria-current");
  }
  try { await currentMod?.leave?.(); } catch { /* Aufräumen darf nie blockieren */ }
  currentMod = null;
  let mod;
  try {
    mod = await import(`./views/${id}.js`);
  } catch (e) {
    // Ein Fehler im Code der Ansicht ist kein „kommt bald“, sondern soll sichtbar sein.
    if (e instanceof SyntaxError || e instanceof ReferenceError) {
      view.replaceChildren(h("p", { class: "error", role: "alert" }, `Fehler in der Ansicht: ${e.message}`));
      return;
    }
    // Datei fehlt (Bereich noch nicht gebaut) oder lässt sich nicht laden.
    view.replaceChildren(h("h1", {}, PAGES.find((p) => p.id === id).label),
      h("p", { class: "lead" }, "Dieser Bereich kommt in einer der nächsten Versionen."));
    return;
  }
  currentMod = mod;
  try {
    await mod.render(view, nav);
  } catch (e) {
    view.replaceChildren(h("p", { class: "error", role: "alert" }, String(e?.message ?? e)));
  }
  view.focus({ preventScroll: true });
  nav.refreshAi();
  nav.refreshToday();
}

async function init() {
  buildMenu();
  // Klick auf den aktiven Menüpunkt setzt die Ansicht auf ihre Startansicht zurück.
  document.getElementById("navlist").addEventListener("click", (e) => {
    const a = e.target.closest("a");
    if (a && a.getAttribute("href") === location.hash) { e.preventDefault(); arg = null; keepArg = false; show(); }
  });
  addEventListener("hashchange", () => {
    if (!keepArg) arg = null;
    keepArg = false;
    show();
  });
  try {
    const info = await call("app_info");
    document.getElementById("version").textContent = `Version ${info.app_version}`;
  } catch { /* außerhalb der App */ }
  show();
}

init();
