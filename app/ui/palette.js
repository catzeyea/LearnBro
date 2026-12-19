// Befehlspalette (Strg+K): Bereich oder Fach öffnen, „Karten erzeugen“, „Frage stellen“. Tastatur zuerst.
import { call } from "./api.js";
import { h } from "./dom.js";

const ACTIONS = [
  ["Heute", "Startseite", (nav) => nav.go("heute")],
  ["Lernen", "Karten wiederholen", (nav) => nav.go("lernen")],
  ["Karten erzeugen", "aus deinem Material", (nav) => nav.go("lernen")],
  ["Fortschritt", "Woche, Serie, Schwachstellen", (nav) => nav.go("fortschritt")],
  ["Arbeiten", "Klassenarbeiten vorbereiten", (nav) => nav.go("arbeiten")],
  ["Material", "Dateien und Moodle", (nav) => nav.go("material")],
  ["Lernzettel", "Zusammenfassungen", (nav) => nav.go("lernzettel")],
  ["Prüfung üben", "Prüfung durchspielen", (nav) => nav.go("pruefung")],
  ["Frage stellen", "Fach-Chat", (nav) => nav.go("fragen")],
  ["Hilfe", "Fragen und Rundgang", (nav) => nav.go("hilfe")],
  ["Einstellungen", "KI, Datenschutz, Konten", (nav) => nav.go("einstellungen")],
];

const norm = (t) => t.toLowerCase().normalize("NFD").replace(/[̀-ͯ]/g, "");

export async function openPalette(nav) {
  if (document.getElementById("palette")) return;
  const opener = document.activeElement;
  let subjects = [];
  try { subjects = await call("list_subjects"); } catch { /* ohne Fächer */ }
  const items = [...ACTIONS.map(([label, sub, run]) => ({ label, sub, run })),
    ...subjects.flatMap((s) => [
      { label: `Lernen: ${s.name}`, sub: "Fach", run: (n) => n.go("lernen", s.id) },
      { label: `Lernzettel: ${s.name}`, sub: "Fach", run: (n) => n.go("lernzettel", s.id) }])];
  const input = h("input", { type: "text", role: "combobox", "aria-expanded": "true", "aria-controls": "palette-list", "aria-label": "Befehl oder Fach suchen", placeholder: "Wohin? Zum Beispiel „Karten“, „Frage“ oder ein Fach …" });
  const list = h("ul", { id: "palette-list", role: "listbox", "aria-label": "Treffer" });
  const dlg = h("dialog", { id: "palette", "aria-label": "Schnellsuche" }, input, list);
  let shown = [], sel = 0;
  const draw = () => {
    const q = norm(input.value.trim());
    shown = items.filter((i) => !q || norm(i.label).includes(q) || norm(i.sub).includes(q)).slice(0, 12);
    sel = Math.min(sel, Math.max(0, shown.length - 1));
    list.replaceChildren(...(shown.length ? shown.map((i, k) => h("li", { id: `pal-${k}`, role: "option", "aria-selected": String(k === sel), onclick: () => choose(k) }, i.label, h("small", {}, i.sub)))
      : [h("li", { class: "none", role: "presentation" }, "Nichts gefunden.")]));
    if (shown.length) input.setAttribute("aria-activedescendant", `pal-${sel}`); else input.removeAttribute("aria-activedescendant");
  };
  const close = () => { dlg.close?.(); dlg.remove(); opener?.focus?.(); };
  const choose = (k) => { const it = shown[k]; if (!it) return; dlg.close?.(); dlg.remove(); it.run(nav); };
  input.addEventListener("input", () => { sel = 0; draw(); });
  input.addEventListener("keydown", (e) => {
    if (e.key === "ArrowDown") { e.preventDefault(); sel = (sel + 1) % Math.max(1, shown.length); draw(); }
    else if (e.key === "ArrowUp") { e.preventDefault(); sel = (sel - 1 + shown.length) % Math.max(1, shown.length); draw(); }
    else if (e.key === "Enter") { e.preventDefault(); choose(sel); }
  });
  dlg.addEventListener("cancel", (e) => { e.preventDefault(); close(); });
  dlg.addEventListener("click", (e) => { if (e.target === dlg) close(); });
  document.body.append(dlg);
  draw();
  dlg.showModal?.() ?? dlg.setAttribute("open", "");
  input.focus();
}
