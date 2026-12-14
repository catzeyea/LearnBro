// Assistent für eine Arbeit (#128): Fach und Termin → Themen und Infos → Zusammenfassung.
// Sobald ein Titel da ist, wird laufend als Entwurf gespeichert.
import { call, friendly } from "./api.js";
import { h, toast } from "./dom.js";

export const KINDS = [["klassenarbeit", "Klassenarbeit"], ["test", "Test"], ["klausur", "Klausur"], ["zwischenpruefung", "Zwischenprüfung"], ["abschlusspruefung", "Abschlussprüfung"]];
const STEPS = ["Fach und Termin", "Was weißt du über die Arbeit?", "Zusammenfassung"];

/** Zeigt den Assistenten in `box`. `a` ist die zu bearbeitende Arbeit oder `null`. */
export function assistant(box, { subjects, a, subjectId, onClose }) {
  let id = a?.id ?? null;
  let step = 0;
  let timer, busy = false, stopped = false;
  const state = {
    subject_id: a?.subject_id ?? subjectId ?? subjects[0].id, title: a?.title ?? "", kind: a?.kind ?? "klassenarbeit",
    due_date: a?.due_date ?? null, topics: [...(a?.topics ?? [])], notes: a?.notes ?? "",
  };
  const input = (status = null) => ({ ...state, topics: [...state.topics], status });
  let saved = a ? JSON.stringify(input()) : null;
  let chain = Promise.resolve(true);

  const err = h("p", { class: "error", role: "alert", hidden: true });
  const info = h("p", { class: "hint", id: "a-saved", "aria-live": "polite" });
  const fail = (text) => { err.textContent = text; err.hidden = !text; };

  // Speichern läuft nacheinander, damit ein Entwurf nie doppelt angelegt wird.
  function save(status = null) {
    clearTimeout(timer);
    chain = chain.then(async () => {
      const data = input(status);
      const key = JSON.stringify(data);
      if (stopped || key === saved) return true;
      if (!data.title.trim()) return false;
      try {
        if (id) await call("assessment_update", { id, input: data });
        else id = await call("assessment_create", { input: data });
        saved = key;
        info.textContent = "Gespeichert.";
        fail("");
        return true;
      } catch (e) { info.textContent = ""; fail(friendly(e)); return false; }
    });
    return chain;
  }
  const touch = () => { info.textContent = ""; clearTimeout(timer); timer = setTimeout(() => save(), 600); };
  const bind = (el, key) => {
    el.value = state[key] ?? "";
    for (const type of ["input", "change"]) el.addEventListener(type, () => {
      const value = key === "due_date" ? el.value || null : el.value;
      if (value !== state[key]) { state[key] = value; touch(); }
    });
    return el;
  };
  const field = (label, el) => h("label", { class: "field" }, h("span", { class: "lbl" }, label), el);

  let pending = () => {}; // getipptes, noch nicht bestätigtes Thema übernehmen
  let check = () => true;
  let first = null;

  function stepBasics() {
    const subj = h("select", { id: "a-subj", "aria-label": "Fach" }, subjects.map((s) => h("option", { value: s.id }, s.name)));
    const kind = h("select", { id: "a-kind", "aria-label": "Art" }, KINDS.map(([v, l]) => h("option", { value: v }, l)));
    const title = h("input", { type: "text", id: "a-title", placeholder: "z. B. Klassenarbeit 2" });
    const date = h("input", { type: "date", id: "a-date" });
    check = () => {
      if (!state.title.trim()) { fail("Bitte einen Titel eingeben, z. B. „Klassenarbeit 2“."); title.focus(); return false; }
      if (date.validity.badInput) { fail("Das Datum ist unvollständig. Ergänze es oder leere das Feld."); date.focus(); return false; }
      return true;
    };
    first = title;
    return h("div", { class: "form grid" }, field("Fach", bind(subj, "subject_id")), field("Art", bind(kind, "kind")),
      field("Titel", bind(title, "title")), field("Datum (optional)", bind(date, "due_date")));
  }

  function stepTopics() {
    const chips = h("div", { class: "row", id: "a-tags" });
    const offers = h("div", { class: "row", id: "a-suggest" });
    const tag = h("input", { type: "text", id: "a-topic", placeholder: "Thema eingeben und Enter drücken" });
    let suggestions = null;
    const has = (t) => state.topics.some((x) => x.toLowerCase() === t.toLowerCase());
    const add = (text) => {
      for (const t of text.split(/[,;\n]/).map((x) => x.trim())) if (t && !has(t)) state.topics.push(t);
      draw(); touch();
    };
    const draw = () => {
      chips.replaceChildren(state.topics.map((t) => h("span", { class: "chip" }, t,
        h("button", { type: "button", class: "chip-x", "aria-label": `Thema „${t}“ entfernen`, onclick: () => { state.topics.splice(state.topics.indexOf(t), 1); draw(); touch(); tag.focus(); } }, "×"))));
      if (!suggestions) return;
      const open = suggestions.filter((t) => !has(t));
      offers.replaceChildren(open.length > 0
        ? open.map((t) => h("button", { type: "button", class: "suggest", onclick: () => { add(t); tag.focus(); } }, `+ ${t}`))
        : h("p", { class: "hint" }, "Keine weiteren Vorschläge aus deinem Material."));
    };
    pending = () => { if (tag.value.trim()) add(tag.value); tag.value = ""; };
    tag.addEventListener("keydown", (e) => {
      if (e.key === "Enter" && !e.isComposing) { e.preventDefault(); pending(); }
    });
    const notes = bind(h("textarea", { id: "a-notes", rows: "7", placeholder: "Was hat die Lehrkraft gesagt? Stichworte, Seitenzahlen, erlaubte Hilfsmittel …" }), "notes");
    const sheet = h("button", { type: "button", id: "a-sheet", onclick: async () => {
      fail("");
      try {
        const path = await call("pick_path", { folder: false });
        if (!path) return;
        sheet.disabled = true;
        const text = await call("topic_sheet_text", { path });
        state.notes = [state.notes.trim(), text].filter(Boolean).join("\n\n");
        notes.value = state.notes;
        touch();
      } catch (e) { fail(friendly(e)); }
      sheet.disabled = false;
    } }, "Themenzettel importieren …");
    draw();
    call("assessment_topic_suggestions", { subjectId: state.subject_id })
      .then((list) => { suggestions = list; draw(); })
      .catch((e) => offers.replaceChildren(h("p", { class: "hint" }, friendly(e))));
    check = () => true;
    first = tag;
    return h("div", { class: "form" }, h("label", {}, "Themen", tag), chips,
      h("p", { class: "lbl" }, "Vorschläge aus deinem Material"), offers,
      h("label", {}, "Hinweise der Lehrkraft und Stichworte", notes),
      h("div", { class: "row" }, sheet, h("span", { class: "hint" }, "Text, Word, PDF oder Foto. Der Text landet im Hinweisfeld.")));
  }

  function stepSummary() {
    const row = (label, value) => [h("dt", {}, label), h("dd", {}, value)];
    check = () => true;
    first = null;
    return h("div", {},
      h("dl", { class: "summary" },
        row("Fach", subjects.find((s) => s.id === state.subject_id)?.name ?? ""),
        row("Art", KINDS.find(([v]) => v === state.kind)?.[1] ?? state.kind),
        row("Titel", state.title),
        row("Datum", state.due_date ? new Date(`${state.due_date}T12:00:00`).toLocaleDateString("de-DE") : "ohne Datum"),
        row("Themen", state.topics.length ? state.topics.map((t) => h("span", { class: "chip" }, t)) : "keine"),
        row("Hinweise", state.notes.trim() || "keine")),
      state.topics.length === 0 && !state.notes.trim() && h("p", { class: "hint" }, "Du hast noch keine Themen oder Hinweise. Du kannst sie auch später ergänzen."));
  }

  async function go(to) {
    if (busy) return;
    pending();
    fail("");
    if (to > step && !check()) return;
    busy = true;
    const done = to === STEPS.length;
    const ok = await save(done && a?.status !== "geschrieben" ? "geplant" : null);
    busy = false;
    if (done) { if (ok) { toast("Gespeichert."); onClose(); } return; }
    // Vorwärts nur, wenn gespeichert ist; zurück geht immer.
    if (ok || to < step) { step = to; show(); }
  }

  async function close() {
    pending();
    await save();
    if (id && !a) toast("Als Entwurf gespeichert.");
    onClose();
  }

  function show() {
    pending = () => {};
    const content = [stepBasics, stepTopics, stepSummary][step]();
    const next = h("button", { type: "submit", class: "primary", id: step === 2 ? "asave" : "anext" }, step === 2 ? "Fertig" : "Weiter");
    const form = h("form", { novalidate: true }, content, err, info,
      h("div", { class: "row end" },
        h("button", { type: "button", id: "aclose", onclick: close }, "Schließen"),
        step > 0 && h("button", { type: "button", id: "aback", onclick: () => go(step - 1) }, "Zurück"),
        next));
    form.addEventListener("submit", (e) => { e.preventDefault(); go(step + 1); });
    box.replaceChildren(h("section", { class: "card", "aria-label": a ? "Arbeit bearbeiten" : "Neue Arbeit" },
      h("h2", {}, a ? "Arbeit bearbeiten" : "Neue Arbeit"),
      h("p", { class: "hint", id: "a-step" }, `Schritt ${step + 1} von ${STEPS.length}: ${STEPS[step]}`), form));
    (first ?? next).focus();
  }

  show();
  return {
    get id() { return id; },
    flush: () => { pending(); return save(); },
    /** Ohne Speichern beenden (die Arbeit wurde gelöscht). */
    stop: () => { stopped = true; clearTimeout(timer); box.replaceChildren(); },
  };
}
