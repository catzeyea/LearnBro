// Rahmen: Menü, Seitenwechsel, Fehleranzeige. Die Inhalte stehen in views/*.js.
import { call, tzOffsetSecs } from "./api.js";
import { h } from "./dom.js";
import { renderChip } from "./ai-info.js";
import { icon } from "./icons.js";
import { enhanceAll } from "./components/select.js";
import { openPalette } from "./palette.js";

const PAGES = [
  { id: "heute", icon: "home", label: "Heute", desc: "Dein nächster Schritt und was heute fällig ist" },
  { id: "faecher", icon: "books", label: "Fächer", desc: "Deine Fächer: anlegen, umbenennen und je Fach arbeiten", group: "top" },
  { id: "lernen", icon: "cards", label: "Lernen", desc: "Karten wiederholen und neue Karten erzeugen" },
  { id: "material", icon: "inbox", label: "Material", desc: "Dateien und Moodle-Kurse hinzufügen, prüfen was gelesen wurde" },
  { id: "lernzettel", icon: "note", label: "Lernzettel", desc: "Zusammenfassungen deines Materials ansehen und erzeugen" },
  { id: "arbeiten", icon: "target", label: "Arbeiten", desc: "Klassenarbeiten, Tests und Prüfungen mit Datum und Themen vorbereiten" },
  { id: "pruefung", icon: "target", label: "Üben", desc: "Eine Prüfung oder ein Übungsblatt wie im Ernstfall durchspielen" },
  { id: "fragen", icon: "chat", label: "Fragen stellen", desc: "Fragen an dein Material stellen, die Antwort nennt die Quelle" },
  { id: "fortschritt", icon: "chart", label: "Fortschritt", desc: "Deine Woche, Lernserie, Punkte und Schwachstellen" },
  { id: "hilfe", icon: "help", label: "Hilfe", desc: "Antworten auf häufige Fragen und ein kurzer Rundgang durch die App" },
  { id: "einstellungen", icon: "settings", label: "Einstellungen", desc: "KI wählen, Datenschutz festlegen, Konten verwalten" },
];

// Vier Hauptbereiche (#193). Jede Seite gehört genau einem Bereich; die Fachfunktionen (Material, Lernzettel,
// Üben, Chat) gehören zu „Inhalte“ und stehen als Tabs auf der Fachseite (Fächer → Fach → Tab, 3 Klicks) sowie in der Schnellsuche.
export const AREAS = [
  { id: "lernen", label: "Lernen", pages: ["heute", "lernen"] },
  { id: "inhalte", label: "Inhalte", pages: ["faecher", "arbeiten"] },
  { id: "fortschritt", label: "Fortschritt", pages: ["fortschritt"] },
  { id: "profil", label: "Profil", pages: ["einstellungen", "hilfe"] },
];
// Seiten, die nur über Fachseite oder Schnellsuche erreichbar sind (keine eigene Menüzeile), mit ihrem Bereich.
const SUBPAGES = { material: "inhalte", lernzettel: "inhalte", pruefung: "inhalte", fragen: "inhalte" };

const view = document.getElementById("view");
let arg = null;
let currentMod = null;
let keepArg = false;

const nav = {
  go(id, a = null) {
    arg = a;
    keepArg = true;
    if (currentId() === id && !parseHash().subject) show(); else location.hash = `#${id}`;
  },
  /** Fachseite öffnen, optional mit Tab. */
  goSubject(subjectId, tab = "fragen") {
    arg = null;
    keepArg = true;
    const hash = `#fach/${encodeURIComponent(subjectId)}/${tab}`;
    if (location.hash === hash) show(); else location.hash = hash;
  },
  /** Aktuelles Fach (Fachseite) oder null. */
  get subject() { return parseHash().subject; },
  get tab() { return parseHash().tab; },
  /** Fächerliste im Menü neu laden (nach Anlegen, Umbenennen, Löschen, Import). */
  async refreshSubjects() { await loadSubjects(); buildMenu(); markCurrent(); },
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

/** Hash lesen: `#fach/<id>/<tab>` (Fachseite) oder `#<seite>`. */
function parseHash() {
  const [first, sub, tab] = location.hash.slice(1).split("/").map(decodeURIComponent);
  if (first === "fach" && sub) return { id: "fach", subject: sub, tab: tab || "fragen" };
  if (first === "styleguide") return { id: "styleguide", subject: null, tab: null };
  return { id: (PAGES.find((p) => p.id === first) ?? PAGES[0]).id, subject: null, tab: null };
}
const currentId = () => parseHash().id;
let subjectsCache = [];

const item = (p) => h("li", {}, h("a", { id: `nav-${p.id}`, href: `#${p.id}`, title: p.desc },
  h("span", { class: "ico", "aria-hidden": "true" }, icon(p.icon)), p.label,
  h("span", { class: "badge", hidden: true }, "0")));

function buildMenu() {
  const by = (id) => PAGES.find((p) => p.id === id);
  const subjectLinks = subjectsCache.map((s) => h("li", {}, h("a", { id: `nav-fach-${s.id}`, href: `#fach/${encodeURIComponent(s.id)}/fragen`, class: "subj" }, s.name)));
  document.getElementById("navlist").replaceChildren(...AREAS.flatMap((area) => [
    h("li", { class: "nav-group", id: `area-${area.id}`, role: "presentation" }, area.label),
    ...area.pages.flatMap((id) => [item(by(id)), ...(id === "faecher" && subjectLinks.length ? [h("li", {}, h("ul", { class: "sublist", "aria-label": "Deine Fächer" }, subjectLinks))] : [])])]));
}

async function loadSubjects() {
  try { subjectsCache = await call("list_subjects"); } catch { subjectsCache = []; }
}

function markCurrent() {
  const { id, subject } = parseHash();
  for (const a of document.querySelectorAll("#navlist a")) a.removeAttribute("aria-current");
  const el = subject ? document.getElementById(`nav-fach-${subject}`) : document.getElementById(`nav-${id}`);
  el?.setAttribute("aria-current", "page");
}

async function show() {
  const id = currentId();
  markCurrent();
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
    view.replaceChildren(h("h1", {}, PAGES.find((p) => p.id === id)?.label ?? "Seite"),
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

const THEMES = [["auto", "Darstellung: automatisch"], ["light", "Darstellung: hell"], ["dark", "Darstellung: dunkel"]];
function applyTheme(t) {
  if (t === "light" || t === "dark") document.documentElement.setAttribute("data-theme", t); else document.documentElement.removeAttribute("data-theme");
  const btn = document.getElementById("themebtn");
  if (btn) btn.textContent = THEMES.find((x) => x[0] === (t ?? "auto"))?.[1] ?? THEMES[0][1];
}

function initChrome() {
  let theme = localStorage.getItem("learnbro.theme") ?? "auto";
  applyTheme(theme);
  document.getElementById("themebtn").addEventListener("click", () => {
    theme = THEMES[(THEMES.findIndex((x) => x[0] === theme) + 1) % THEMES.length][0];
    localStorage.setItem("learnbro.theme", theme); applyTheme(theme);
  });
  const navEl = document.getElementById("nav"), toggle = document.getElementById("navtoggle");
  toggle.addEventListener("click", () => { const open = navEl.classList.toggle("open"); toggle.setAttribute("aria-expanded", String(open)); });
  // Auf schmalen Fenstern nach einer Auswahl wieder einklappen.
  navEl.addEventListener("click", (e) => { if (e.target.closest("a") && navEl.classList.contains("open")) { navEl.classList.remove("open"); toggle.setAttribute("aria-expanded", "false"); } });
  addEventListener("keydown", (e) => {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") { e.preventDefault(); openPalette(nav); }
  });
}

async function init() {
  await loadSubjects();
  enhanceAll(document);
  initChrome();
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
