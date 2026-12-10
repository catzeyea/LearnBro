// Gemeinsames Panel: Karten oder Lernzettel aus dem Material erzeugen.
import { call, friendly } from "./api.js";
import { h, plural } from "./dom.js";
import { fmtElapsed, listen, progress } from "./progress.js";
import { aiLine } from "./ai-info.js";
import { estimateBox, rememberDuration } from "./estimate.js";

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
  const ai = aiLine(kind === "cards" ? "task" : "sheet", nav);
  let aiName = "";
  const purpose = kind === "cards" ? "task" : "sheet";
  const est = estimateBox(purpose, () => {
    if (!subj.value) return null;
    if (mode.value === "item" && !item.value) return null;
    return { subjectId: subj.value, kind: mode.value, value: mode.value === "item" ? item.value : mode.value === "topic" ? topic.value : "" };
  }, (reason) => { blocked = reason; go.disabled = !!reason; go.title = reason ?? ""; });
  let blocked = null;
  const go = h("button", { class: "primary" }, kind === "cards" ? "Karten erzeugen" : "Lernzettel erzeugen");

  const loadItems = async () => {
    try {
      const items = await call("items_of", { subjectId: subj.value });
      item.replaceChildren(...items.map((i) => h("option", { value: i.id }, i.title)));
    } catch { item.replaceChildren(); }
    est.refresh();
  };
  const sync = () => { item.hidden = mode.value !== "item"; topic.hidden = mode.value !== "topic"; est.refresh(); };
  mode.addEventListener("change", sync);
  item.addEventListener("change", () => est.refresh());
  let typing; topic.addEventListener("input", () => { clearTimeout(typing); typing = setTimeout(() => est.refresh(), 400); });
  const refreshAi = async () => { const r = await ai.refresh(subj.value); aiName = r?.purpose?.ready ? r.purpose.model : ""; };
  subj.addEventListener("change", () => { loadItems(); refreshAi(); });
  loadItems(); sync(); refreshAi();

  go.addEventListener("click", async () => {
    const value = mode.value === "item" ? item.value : mode.value === "topic" ? topic.value : "";
    if (mode.value === "item" && !value) { out.replaceChildren(h("p", { class: "error" }, "Dieses Fach hat kein lesbares Material.")); return; }
    go.disabled = true;
    let took = 0;
    const p = progress({ title: kind === "cards" ? "Karten werden erzeugt …" : "Lernzettel wird erzeugt …", steps: Object.entries(STEPS),
      note: "Das dauert je nach KI ein paar Minuten. Du kannst das Fenster offen lassen.", ai: aiName });
    out.replaceChildren(p.el);
    const unlisten = await listen("gen-step", (k) => p.step(k));
    try {
      const args = { subjectId: subj.value, kind: mode.value, value };
      const made = kind === "cards"
        ? await call("make_cards", { ...args, count: Number(count.value) })
        : await call("make_sheet", { ...args, style: style.value, length: length.value });
      out.replaceChildren(h("p", { class: "ok" }, kind === "cards"
        ? `✓ ${plural(made.count, "Karte", "Karten")} erzeugt, jede mit Quelle.`
        : `✓ Lernzettel mit ${plural(made.count, "Abschnitt", "Abschnitten")} erzeugt.`),
        h("p", { class: "hint" }, `Dauer: ${fmtElapsed(took = p.stop())}`),
        made.fixed > 0 && h("p", { class: "hint" }, `${plural(made.fixed, "Fehler wurde", "Fehler wurden")} beim Prüfen gefunden und korrigiert.`),
        made.dropped.length > 0 && h("p", { class: "hint" }, `Verworfen (keine gültige Quelle): ${made.dropped.length}`));
      rememberDuration(purpose, aiName, took);
      onDone?.(made);
    } catch (e) {
      p.stop();
      const msg = friendly(e);
      out.replaceChildren(h("p", { class: "error", role: "alert" }, msg),
        /Modell|Key|Anbieter|Ollama|Verbindung|Embedding|Cloud/i.test(msg) && nav && h("button", { onclick: () => nav.go("einstellungen") }, "KI-Einstellungen öffnen"));
    }
    unlisten();
    go.disabled = !!blocked;
  });

  return h("section", { class: "card gen" },
    h("h2", {}, kind === "cards" ? "Karten erzeugen" : "Lernzettel erzeugen"),
    h("p", { class: "hint" }, "Die KI schreibt, prüft gegen deine Quellen und verwirft alles ohne Quelle."),
    h("div", { class: "row" }, subjects.length > 1 && subj, mode, item, topic),
    h("div", { class: "row" }, kind === "cards" ? count : [style, length]), ai.el, est.el, h("div", { class: "row" }, go), out);
}
