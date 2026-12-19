// Fachseite: Kopf mit Fortschritt, Cloud-Schalter und KI, darunter Tabs. Die Tabs zeigen die
// bekannten Ansichten, aber für dieses Fach (ohne eigene Fach-Auswahl).
import { call, friendly, tzOffsetSecs } from "../api.js";
import { h, plural, toast } from "../dom.js";
import { quizKarte } from "../quiz.js";
import { touchRecent } from "../recent.js";

export const TABS = [
  ["fragen", "Chat", "fragen"],
  ["uebersicht", "Studio", null],
  ["material", "Quellen", "material"],
  ["lernen", "Lernen", "lernen"],
  ["ueben", "Üben", "pruefung"],
];
// Der Tab „Lernen“ bündelt Lernzettel und Karteikarten. Alte Links (#fach/…/karten, …/lernzettel) führen dorthin.
const TAB_ALIAS = { karten: "lernen", lernzettel: "lernen" };
const TAB_OF_VIEW = { ...Object.fromEntries(TABS.filter((t) => t[2]).map((t) => [t[2], t[0]])), lernzettel: "lernen" };

export async function render(root, nav) {
  const subjectId = nav.subject;
  let home, ai;
  try {
    home = await call("home", { tzOffsetSecs: tzOffsetSecs() });
    ai = await call("ai_status").catch(() => null);
  } catch (e) { root.replaceChildren(h("p", { class: "error", role: "alert" }, friendly(e))); return; }
  const s = home.subjects.find((x) => x.id === subjectId);
  if (!s) {
    root.replaceChildren(h("h1", {}, "Fach nicht gefunden"), h("p", {}, "Dieses Fach gibt es nicht mehr."), h("button", { class: "primary", onclick: () => nav.go("faecher") }, "Zu deinen Fächern"));
    return;
  }
  touchRecent("fach", subjectId, s.name);
  const wanted = TAB_ALIAS[nav.tab] ?? nav.tab;
  const tab = TABS.some((t) => t[0] === wanted) ? wanted : "fragen";
  const cloud = ai?.subjects?.find((x) => x.id === subjectId);
  const pct = s.cards > 0 ? Math.round(((s.cards - s.due) / s.cards) * 100) : 0;

  const cloudBox = cloud && h("label", { class: "check" },
    h("input", { type: "checkbox", id: "fach-cloud", checked: cloud.cloud_allowed, onchange: async (e) => {
      try { await call("ai_set_cloud", { subjectId, allowed: e.target.checked }); toast(e.target.checked ? "Cloud-KI erlaubt." : "Nur noch lokal."); }
      catch (err) { e.target.checked = !e.target.checked; toast(friendly(err)); }
    } }), " Cloud-KI für dieses Fach erlauben");
  const head = h("header", { class: "fachhead" },
    h("div", {}, h("h1", { id: "fachname" }, s.name),
      h("p", { class: "hint" }, `${plural(s.items, "Material", "Materialien")} · ${plural(s.cards, "Karte", "Karten")} · ${plural(s.sheets, "Lernzettel", "Lernzettel")}`),
      s.cards > 0 && h("div", { class: "row" }, h("progress", { max: 100, value: pct, "aria-label": "Gelernt" }), h("span", { class: "hint" }, `${pct} % der Karten gerade nicht fällig`))),
    h("div", { class: "fachmeta" }, cloudBox,
      ai && h("p", { class: "hint", id: "fach-ai" }, `Aktive KI: ${ai.ready ? ai.model : "nicht eingerichtet"}`)));

  const bar = h("div", { class: "tabs", role: "tablist", "aria-label": `Bereiche von ${s.name}` });
  const buttons = TABS.map(([id, label]) => h("a", { role: "tab", id: `tab-${id}`, href: `#fach/${encodeURIComponent(subjectId)}/${id}`,
    "aria-selected": String(id === tab), tabindex: id === tab ? "0" : "-1" }, label));
  buttons.forEach((b) => bar.append(b));
  bar.addEventListener("keydown", (e) => {
    const i = buttons.findIndex((b) => b.getAttribute("aria-selected") === "true");
    const j = e.key === "ArrowRight" ? (i + 1) % buttons.length : e.key === "ArrowLeft" ? (i - 1 + buttons.length) % buttons.length : -1;
    if (j >= 0) { e.preventDefault(); buttons[j].click(); }
  });
  const pane = h("div", { class: "tabpane", role: "tabpanel", "aria-labelledby": `tab-${tab}` });
  root.replaceChildren(head, bar, pane);
  // Die Überschriften der eingebetteten Ansichten sind Unterüberschriften der Fachseite.
  new MutationObserver((list) => {
    for (const m of list) for (const n of m.addedNodes) {
      if (n.nodeType !== 1) continue;
      for (const el of n.tagName === "H1" ? [n] : n.querySelectorAll?.("h1") ?? []) el.setAttribute("aria-level", "2");
    }
  }).observe(pane, { childList: true, subtree: true });

  if (tab === "uebersicht") return overview(pane, nav, s);
  if (tab === "lernen") return lernenTab(pane, nav, subjectId);
  const viewName = TABS.find((t) => t[0] === tab)[2];
  const mod = await import(`./${viewName}.js`);
  // Eingebettete Ansicht: Wechsel zu einem Tab-Bereich bleibt im Fach, alles andere geht global.
  const sub = Object.create(nav);
  Object.defineProperty(sub, "arg", { value: null, writable: true });
  const run = async (arg) => { sub.arg = arg; await mod.render(pane, sub); };
  sub.go = (id, a = null) => {
    if (id === viewName) { run(a); return; }
    if (TAB_OF_VIEW[id]) { nav.goSubject(subjectId, TAB_OF_VIEW[id]); return; }
    nav.go(id, a);
  };
  try { await run(null); } catch (e) { pane.replaceChildren(h("p", { class: "error", role: "alert" }, friendly(e))); }
}

/** Tab „Lernen“: Lernzettel und Karteikarten an einem Ort, jeweils mit eigenem Erzeugen-Panel. */
async function lernenTab(pane, nav, subjectId) {
  const sheetsBox = h("section", { id: "lernen-zettel", "aria-label": "Lernzettel" });
  const cardsBox = h("section", { id: "lernen-karten", "aria-label": "Karteikarten" });
  pane.replaceChildren(sheetsBox, cardsBox);
  const [sheets, cards] = await Promise.all([import("./lernzettel.js"), import("./lernen.js")]);
  const embed = (box, mod, view, onRun) => {
    const sub = Object.create(nav);
    Object.defineProperty(sub, "arg", { value: null, writable: true });
    const run = async (arg) => { sub.arg = arg; onRun?.(arg); await mod.render(box, sub); };
    sub.go = (id, a = null) => {
      if (id === view) { run(a); return; }
      if (id === "lernzettel") { sheetsSub.go("lernzettel", a); return; }
      if (id === "lernen") { cardsSub.go("lernen", a); return; }
      nav.go(id, a);
    };
    sub.run = run;
    return sub;
  };
  // Läuft eine Lernsitzung, nimmt sie den ganzen Tab ein und die Lernzettel werden ausgeblendet.
  const sheetsSub = embed(sheetsBox, sheets, "lernzettel");
  const cardsSub = embed(cardsBox, cards, "lernen", (arg) => { sheetsBox.hidden = !!arg; });
  const fail = (box) => (e) => box.replaceChildren(h("p", { class: "error", role: "alert" }, friendly(e)));
  await Promise.all([sheetsSub.run(null).catch(fail(sheetsBox)), cardsSub.run(null).catch(fail(cardsBox))]);
}

function overview(pane, nav, s) {
  const step = s.items === 0 ? ["Material hinzufügen", "Importiere Dateien oder einen Moodle-Kurs.", "material"]
    : s.due > 0 ? [`${plural(s.due, "Karte", "Karten")} lernen`, "Fällige Karten wiederholen.", "lernen"]
      : s.cards === 0 ? ["Karten erzeugen", "Aus deinem Material entstehen Lernkarten.", "lernen"]
        : s.sheets === 0 ? ["Lernzettel erzeugen", "Eine Zusammenfassung zum Durchlesen.", "lernen"]
          : ["Prüfung üben", "Spiele eine Prüfung durch.", "ueben"];
  pane.append(h("div", { class: "card hero" }, h("div", {}, h("h2", {}, "Nächster Schritt: ", step[0]), h("p", {}, step[1])),
    h("button", { class: "primary big", id: "nextstep", onclick: () => nav.goSubject(s.id, step[2]) }, step[0])),
  h("div", { class: "stats" },
    ...[["Materialien", s.items, "material"], ["Textstücke", s.chunks, "material"], ["Karten", s.cards, "lernen"], ["Fällig", s.due, "lernen"], ["Lernzettel", s.sheets, "lernen"]].map(([label, n, t]) =>
      h("a", { class: "stat", href: `#fach/${encodeURIComponent(s.id)}/${t}` }, h("b", {}, String(n)), h("span", {}, label)))),
  quizKarte({ nav, subjectId: s.id }));
}
