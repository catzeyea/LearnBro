// Gemeinsames Panel: Karten oder Lernzettel aus dem Material erzeugen.
import { call, friendly } from "./api.js";
import { h, plural } from "./dom.js";

const STEPS = { draft: "Entwurf schreiben", critique: "Gegen die Quellen prüfen", revise: "Überarbeiten" };
const STYLES = [["standard", "Lernzettel (Standard)"], ["cheatsheet", "Cheat-Sheet (1 Seite)"], ["glossary", "Glossar"],
  ["comparison", "Vergleichstabellen"], ["mindmap", "Übersicht (Mindmap)"], ["beginner", "Einsteiger-Erklärung"]];
const LENGTHS = [["short", "kurz"], ["normal", "normal"], ["long", "ausführlich"]];

/**
 * kind: "cards" | "sheet". subjects: [{id,name}]. onDone(made) nach Erfolg.
 */
export function panel({ kind, subjects, subjectId, onDone, nav }) {
  const subj = h("select", { "aria-label": "Fach" }, subjects.map((s) => h("option", { value: s.id }, s.name)));
  if (subjectId) subj.value = subjectId;
  const mode = h("select", { "aria-label": "Woraus" },
    h("option", { value: "subject" }, "Aus dem ganzen Fach"),
    h("option", { value: "item" }, "Aus einem Material"),
    h("option", { value: "topic" }, "Zu einem Thema"));
  const item = h("select", { "aria-label": "Material", hidden: true });
  const topic = h("input", { type: "text", placeholder: "Thema, z. B. OPC UA", "aria-label": "Thema", hidden: true });
  const count = h("select", { "aria-label": "Anzahl" }, [5, 10, 20, 30].map((n) => h("option", { value: n, selected: n === 10 }, `${n} Karten`)));
  const style = h("select", { "aria-label": "Format" }, STYLES.map(([v, l]) => h("option", { value: v }, l)));
  const length = h("select", { "aria-label": "Länge" }, LENGTHS.map(([v, l]) => h("option", { value: v, selected: v === "normal" }, l)));
  const out = h("div", { "aria-live": "polite" });
  const go = h("button", { class: "primary" }, kind === "cards" ? "Karten erzeugen" : "Lernzettel erzeugen");

  const loadItems = async () => {
    try {
      const items = await call("items_of", { subjectId: subj.value });
      item.replaceChildren(...items.map((i) => h("option", { value: i.id }, i.title)));
    } catch { item.replaceChildren(); }
  };
  const sync = () => { item.hidden = mode.value !== "item"; topic.hidden = mode.value !== "topic"; };
  mode.addEventListener("change", sync);
  subj.addEventListener("change", loadItems);
  loadItems(); sync();

  go.addEventListener("click", async () => {
    const value = mode.value === "item" ? item.value : mode.value === "topic" ? topic.value : "";
    if (mode.value === "item" && !value) { out.replaceChildren(h("p", { class: "error" }, "Dieses Fach hat kein lesbares Material.")); return; }
    go.disabled = true;
    const list = h("ol", { class: "gensteps" }, Object.entries(STEPS).map(([k, l]) => h("li", { "data-step": k }, l)));
    out.replaceChildren(h("p", { class: "hint" }, "Das dauert je nach KI ein paar Minuten. Du kannst das Fenster offen lassen."), list);
    const mark = (k) => {
      let seen = true;
      for (const li of list.children) {
        if (li.dataset.step === k) { li.className = "now"; seen = false; } else li.className = seen ? "done" : "";
      }
    };
    let unlisten;
    try { unlisten = await window.__TAURI__?.event?.listen("gen-step", (e) => mark(e.payload)); } catch { /* ohne Fortschritt */ }
    try {
      const args = { subjectId: subj.value, kind: mode.value, value };
      const made = kind === "cards"
        ? await call("make_cards", { ...args, count: Number(count.value) })
        : await call("make_sheet", { ...args, style: style.value, length: length.value });
      out.replaceChildren(h("p", { class: "ok" }, kind === "cards"
        ? `✓ ${plural(made.count, "Karte", "Karten")} erzeugt, jede mit Quelle.`
        : `✓ Lernzettel mit ${plural(made.count, "Abschnitt", "Abschnitten")} erzeugt.`),
        made.fixed > 0 && h("p", { class: "hint" }, `${plural(made.fixed, "Fehler wurde", "Fehler wurden")} beim Prüfen gefunden und korrigiert.`),
        made.dropped.length > 0 && h("p", { class: "hint" }, `Verworfen (keine gültige Quelle): ${made.dropped.length}`));
      onDone?.(made);
    } catch (e) {
      const msg = friendly(e);
      out.replaceChildren(h("p", { class: "error", role: "alert" }, msg),
        /Modell|Key|Anbieter|Ollama|Verbindung|Embedding|Cloud/i.test(msg) && nav && h("button", { onclick: () => nav.go("einstellungen") }, "KI-Einstellungen öffnen"));
    }
    unlisten?.();
    go.disabled = false;
  });

  return h("section", { class: "card gen" },
    h("h2", {}, kind === "cards" ? "Karten erzeugen" : "Lernzettel erzeugen"),
    h("p", { class: "hint" }, "Die KI schreibt, prüft gegen deine Quellen und verwirft alles ohne Quelle."),
    h("div", { class: "row" }, subjects.length > 1 && subj, mode, item, topic),
    h("div", { class: "row" }, kind === "cards" ? count : [style, length], go), out);
}
