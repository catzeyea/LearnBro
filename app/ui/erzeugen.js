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
const DIFFICULTIES = [
  ["basic", "Grundlagen", "Zentrale Begriffe und einfache Fakten."],
  ["standard", "Standard", "Ausgewogene Mischung."],
  ["exam", "Prüfungsniveau", "Anwendung, Begründung und Zusammenhänge wie in der Abschlussprüfung."]];
const CARD_TYPES = [
  ["mixed", "Gemischt", "Die KI wählt, was zum Material passt."],
  ["qa", "Frage und Antwort", "Vorne eine Frage, hinten die kurze Antwort."],
  ["cloze", "Lückentext", "Vorne ein Satz mit Lücke (____), hinten das Fehlende."],
  ["definition", "Begriff und Definition", "Vorne ein Fachbegriff, hinten seine Definition."]];
const MAX_CARDS = 30;
const MEMORY = "lb.karten.optionen";

const field = (label, control, help) => h("label", { class: "field" }, h("span", { class: "lbl" }, label), control, help && h("span", { class: "hint" }, help));
const options = (rows, value) => rows.map(([v, l]) => h("option", { value: v, selected: v === value }, l));
const load = () => { try { return JSON.parse(localStorage.getItem(MEMORY)) ?? {}; } catch { return {}; } };
const save = (o) => { try { localStorage.setItem(MEMORY, JSON.stringify(o)); } catch { /* ohne Speicher */ } };

/**
 * kind: "cards" | "sheet". subjects: [{id,name}]. onDone(made) nach Erfolg.
 */
export function panel({ kind, subjects, subjectId, onDone, nav }) {
  const cards = kind === "cards";
  const mem = cards ? load() : {};
  const subj = h("select", { id: "gen-subj" }, subjects.map((s) => h("option", { value: s.id }, s.name)));
  if (subjectId) subj.value = subjectId;
  const mode = h("select", { id: "gen-mode" },
    h("option", { value: "subject" }, "Aus dem ganzen Fach"),
    h("option", { value: "item" }, "Aus einem Material"),
    h("option", { value: "items" }, "Aus mehreren Materialien"),
    h("option", { value: "topic" }, "Zu einem Thema"));
  const item = h("select", { id: "gen-item" });
  const itemsBox = h("div", { class: "itemsbox", role: "group", "aria-label": "Materialien" });
  const topic = h("input", { type: "text", id: "gen-topic", placeholder: "z. B. OPC UA" });
  const count = h("input", { type: "number", id: "gen-count", min: "1", max: String(MAX_CARDS), value: String(mem.count ?? 10), class: "num-in" });
  const difficulty = h("select", { id: "gen-diff" }, DIFFICULTIES.map(([v, l]) => h("option", { value: v, selected: v === (mem.difficulty ?? "standard") }, l)));
  const cardType = h("select", { id: "gen-type" }, CARD_TYPES.map(([v, l]) => h("option", { value: v, selected: v === (mem.cardType ?? "mixed") }, l)));
  const style = h("select", { id: "gen-style" }, options(STYLES, "standard"));
  const length = h("select", { id: "gen-length" }, options(LENGTHS, "normal"));
  const override = h("select", { id: "gen-ai" }, h("option", { value: "" }, "Standard (wie in den Einstellungen)"));
  const itemField = field("Material", item);
  const topicField = field("Thema", topic, "Sucht die passendsten Textstücke zum Thema.");
  const diffHelp = h("span", { class: "hint" });
  const typeHelp = h("span", { class: "hint" });
  const out = h("div", { "aria-live": "polite" });
  const purpose = cards ? "task" : "sheet";
  const ai = aiLine(purpose, nav);
  let aiName = "";
  let blocked = null;
  const go = h("button", { class: "primary" }, cards ? "Karten erzeugen" : "Lernzettel erzeugen");

  const chosenItems = () => [...itemsBox.querySelectorAll("input:checked")].map((i) => i.value);
  const selection = () => {
    if (!subj.value) return null;
    if (mode.value === "item" && !item.value) return null;
    if (mode.value === "items" && chosenItems().length === 0) return null;
    return {
      subjectId: subj.value, kind: mode.value,
      value: mode.value === "item" ? item.value : mode.value === "topic" ? topic.value : "",
      items: mode.value === "items" ? chosenItems() : null,
      ai: override.value || null,
    };
  };
  const est = estimateBox(purpose, selection, (reason) => { blocked = reason; go.disabled = !!reason; go.title = reason ?? ""; });
  const refreshAi = async () => { const r = await ai.refresh(subj.value, override.value || null); aiName = r?.purpose?.ready ? r.purpose.model : ""; };
  const refreshAll = () => { est.refresh(); refreshAi(); };

  const helpTexts = () => {
    diffHelp.textContent = DIFFICULTIES.find((d) => d[0] === difficulty.value)?.[2] ?? "";
    typeHelp.textContent = CARD_TYPES.find((d) => d[0] === cardType.value)?.[2] ?? "";
  };
  const loadItems = async () => {
    try {
      const items = await call("items_of", { subjectId: subj.value });
      item.replaceChildren(...items.map((i) => h("option", { value: i.id }, i.title)));
      itemsBox.replaceChildren(...items.map((i) => h("label", { class: "check" },
        h("input", { type: "checkbox", value: i.id, onchange: () => est.refresh() }), ` ${i.title}`)));
    } catch { item.replaceChildren(); itemsBox.replaceChildren(); }
    est.refresh();
  };
  const sync = () => {
    itemField.hidden = mode.value !== "item"; topicField.hidden = mode.value !== "topic"; itemsBox.hidden = mode.value !== "items";
    est.refresh();
  };
  mode.addEventListener("change", sync);
  item.addEventListener("change", () => est.refresh());
  override.addEventListener("change", refreshAll);
  let typing; topic.addEventListener("input", () => { clearTimeout(typing); typing = setTimeout(() => est.refresh(), 400); });
  subj.addEventListener("change", () => { loadItems(); refreshAi(); });
  difficulty.addEventListener("change", helpTexts); cardType.addEventListener("change", helpTexts);
  call("ai_status").then((st) => override.append(...st.providers.map((p) => h("option", { value: p.id }, p.label)))).catch(() => {});
  helpTexts(); loadItems(); sync(); refreshAi();

  go.addEventListener("click", async () => {
    const sel = selection();
    if (mode.value === "item" && !item.value) { out.replaceChildren(h("p", { class: "error" }, "Dieses Fach hat kein lesbares Material.")); return; }
    if (mode.value === "items" && !sel) { out.replaceChildren(h("p", { class: "error" }, "Bitte mindestens ein Material ankreuzen.")); return; }
    const n = Math.min(MAX_CARDS, Math.max(1, Math.round(Number(count.value)) || 10));
    count.value = String(n);
    go.disabled = true;
    let took = 0;
    const p = progress({ title: cards ? "Karten werden erzeugt …" : "Lernzettel wird erzeugt …", steps: Object.entries(STEPS),
      note: "Das dauert je nach KI ein paar Minuten. Du kannst das Fenster offen lassen.", ai: aiName });
    out.replaceChildren(p.el);
    const unlisten = await listen("gen-step", (k) => p.step(k));
    try {
      const args = { subjectId: subj.value, kind: mode.value, value: sel.value, items: sel.items, ai: sel.ai };
      if (cards) save({ count: n, difficulty: difficulty.value, cardType: cardType.value });
      const made = cards
        ? await call("make_cards", { ...args, count: n, difficulty: difficulty.value, cardType: cardType.value })
        : await call("make_sheet", { ...args, style: style.value, length: length.value });
      took = p.stop();
      out.replaceChildren(h("p", { class: "ok" }, cards
        ? `✓ ${plural(made.count, "Karte", "Karten")} erzeugt, jede mit Quelle.`
        : `✓ Lernzettel mit ${plural(made.count, "Abschnitt", "Abschnitten")} erzeugt.`),
        h("p", { class: "hint" }, `Dauer: ${fmtElapsed(took)}`),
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
    h("h2", {}, cards ? "Karten erzeugen" : "Lernzettel erzeugen"),
    h("p", { class: "hint" }, "Die KI schreibt, prüft gegen deine Quellen und verwirft alles ohne Quelle."),
    h("div", { class: "form grid" },
      subjects.length > 1 && field("Fach", subj),
      field("Woraus?", mode, "Material wird vorher in „Material“ importiert."),
      itemField, itemsBox, topicField),
    h("div", { class: "form grid" },
      cards && [
        field(`Anzahl Karten (1–${MAX_CARDS})`, count, "Weniger, wenn das Material nicht mehr hergibt."),
        field("Schwierigkeit", difficulty, diffHelp), field("Kartentyp", cardType, typeHelp)],
      !cards && [field("Format", style), field("Länge", length)]),
    h("details", { class: "more" }, h("summary", {}, "Erweitert: andere KI nur für diesen Lauf"),
      h("div", { class: "form" }, field("KI für diesen Lauf", override, "Ändert nichts an deinen Einstellungen. Cloud-KI braucht die Freigabe des Fachs."))),
    ai.el, est.el, h("div", { class: "row" }, go), out);
}
