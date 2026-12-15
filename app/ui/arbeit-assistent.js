// Assistent „Arbeit anlegen“ (#128) in drei Schritten: 1 Fach, Art, Titel, Datum – 2 Themen und Hinweise
// („Was weißt du über die Arbeit?“) – 3 Zusammenfassung. Auto-Speichern als Entwurf (nur auf diesem Rechner,
// im Browser-Speicher), Themen als Tags, Vorschläge aus dem Material, Tastaturbedienung.
import { call, friendly } from "./api.js";
import { h } from "./dom.js";

const DRAFT_KEY = "lb.arbeit.entwurf";
const TODAY = () => new Date().toISOString().slice(0, 10);

/** Eingabefeld, in dem Enter, Komma oder Semikolon ein Thema als Tag hinzufügt. */
export function tagInput({ tags, onChange, label = "Thema hinzufügen" }) {
  const list = h("ul", { class: "tags", "aria-label": "Themen" });
  const input = h("input", { type: "text", id: "a-topic-input", "aria-label": label, placeholder: "Thema eingeben, Enter fügt hinzu" });
  const has = (t) => tags.some((x) => x.toLowerCase() === t.toLowerCase());
  const draw = () => {
    list.replaceChildren(...tags.map((t) => h("li", { class: "chip" }, t, " ",
      h("button", { type: "button", class: "link tag-x", "aria-label": `${t} entfernen`, onclick: () => { tags.splice(tags.indexOf(t), 1); draw(); onChange?.(); input.focus(); } }, "×"))));
  };
  const add = (raw) => {
    let added = false;
    for (const t of String(raw).split(/[\n,;]/).map((x) => x.trim()).filter(Boolean)) {
      if (!has(t)) { tags.push(t); added = true; }
    }
    if (added) { draw(); onChange?.(); }
    return added;
  };
  input.addEventListener("keydown", (e) => {
    if (e.key === "Enter" || e.key === ",") { e.preventDefault(); add(input.value); input.value = ""; }
    else if (e.key === "Backspace" && input.value === "" && tags.length > 0) { tags.pop(); draw(); onChange?.(); }
  });
  input.addEventListener("paste", (e) => {
    const text = e.clipboardData?.getData("text") ?? "";
    if (/[\n,;]/.test(text)) { e.preventDefault(); add(text); }
  });
  input.addEventListener("blur", () => { if (input.value.trim()) { add(input.value); input.value = ""; } });
  draw();
  return { el: h("div", { class: "taginput" }, list, input), add, input };
}

/**
 * `a`: vorhandene Arbeit zum Bearbeiten, sonst null (neu). `onDone(id)` nach dem Speichern, `onCancel()` beim Abbrechen.
 * Beim Bearbeiten steht „Speichern“ in jedem Schritt, beim Anlegen erst in der Zusammenfassung.
 */
export function arbeitAssistent({ subjects, subjectId, kinds, a, onDone, onCancel }) {
  const saved = !a ? readDraft() : null;
  const st = {
    step: 1,
    subject_id: a?.subject_id ?? saved?.subject_id ?? subjectId ?? subjects[0].id,
    title: a?.title ?? saved?.title ?? "",
    kind: a?.kind ?? saved?.kind ?? "klassenarbeit",
    due_date: a?.due_date ?? saved?.due_date ?? "",
    notes: a?.notes ?? saved?.notes ?? "",
    topics: [...(a?.topics ?? saved?.topics ?? [])],
  };
  if (!subjects.some((s) => s.id === st.subject_id)) st.subject_id = subjects[0].id;
  const root = h("section", { class: "card assistent", "aria-label": a ? "Arbeit bearbeiten" : "Neue Arbeit" });
  const kindLabel = (v) => kinds.find(([k]) => k === v)?.[1] ?? v;
  const subjectName = (id) => subjects.find((s) => s.id === id)?.name ?? "";
  let dirty = false;

  const save = () => { if (!a) writeDraft(st); };
  const touch = () => { dirty = true; save(); };

  const STEPS = ["Fach und Art", "Themen und Hinweise", "Zusammenfassung"];
  const steps = () => h("ol", { class: "wsteps", "aria-label": "Schritte" }, STEPS.map((t, i) =>
    h("li", { class: i + 1 === st.step ? "now" : i + 1 < st.step ? "done" : "", "aria-current": i + 1 === st.step ? "step" : null }, `${i + 1}. ${t}`)));

  const errBox = () => h("p", { class: "error", role: "alert", hidden: true, id: "a-err" });
  const showErr = (box, msg, focus) => { box.textContent = msg; box.hidden = false; focus?.focus(); };

  function validateBasics(err) {
    if (!st.title.trim()) { showErr(err, "Bitte einen Titel eingeben, z. B. „Klassenarbeit 2“.", root.querySelector("#a-title")); return false; }
    return true;
  }

  async function submit(err, btn) {
    if (!validateBasics(err)) { if (st.step !== 1) { st.step = 1; draw(); showErr(root.querySelector("#a-err"), "Bitte einen Titel eingeben, z. B. „Klassenarbeit 2“.", root.querySelector("#a-title")); } return; }
    const input = { subject_id: st.subject_id, title: st.title, kind: st.kind, due_date: st.due_date || null, notes: st.notes, status: a?.status ?? null, topics: st.topics };
    btn.disabled = true;
    try {
      const id = a ? (await call("assessment_update", { id: a.id, input }), a.id) : await call("assessment_create", { input });
      clearDraft();
      onDone(id);
    } catch (e) { btn.disabled = false; showErr(err, friendly(e), null); }
  }

  function draw() {
    const err = errBox();
    let body, nav;
    if (st.step === 1) {
      const subj = h("select", { id: "a-subj", "aria-label": "Fach" }, subjects.map((s) => h("option", { value: s.id }, s.name)));
      subj.value = st.subject_id;
      subj.addEventListener("change", () => { st.subject_id = subj.value; touch(); });
      const kind = h("select", { id: "a-kind", "aria-label": "Art" }, kinds.map(([v, l]) => h("option", { value: v }, l)));
      kind.value = st.kind;
      kind.addEventListener("change", () => { st.kind = kind.value; touch(); });
      const title = h("input", { type: "text", id: "a-title", value: st.title, placeholder: "z. B. Klassenarbeit 2", "aria-describedby": "a-err" });
      title.addEventListener("input", () => { st.title = title.value; err.hidden = true; touch(); });
      title.addEventListener("keydown", (e) => { if (e.key === "Enter") { e.preventDefault(); next(err); } });
      const date = h("input", { type: "date", id: "a-date", value: st.due_date });
      const dateHint = h("p", { class: "hint", id: "a-date-hint", hidden: true, role: "status" }, "Das Datum liegt in der Vergangenheit. Du kannst die Arbeit trotzdem anlegen.");
      const checkDate = () => { dateHint.hidden = !(st.due_date && st.due_date < TODAY()); };
      date.addEventListener("input", () => { st.due_date = date.value; checkDate(); touch(); });
      checkDate();
      body = [h("div", { class: "form grid" },
        h("label", { class: "field" }, h("span", { class: "lbl" }, "Fach"), subj), h("label", { class: "field" }, h("span", { class: "lbl" }, "Art"), kind),
        h("label", { class: "field" }, h("span", { class: "lbl" }, "Titel"), title), h("label", { class: "field" }, h("span", { class: "lbl" }, "Datum (optional)"), date)), dateHint, err];
    } else if (st.step === 2) {
      const tags = tagInput({ tags: st.topics, onChange: () => { touch(); showSugg(); } });
      const notes = h("textarea", { id: "a-notes", rows: "6", placeholder: "Was hat die Lehrkraft gesagt? Was kommt dran, was nicht, was ist erlaubt?", "aria-label": "Hinweise" });
      notes.value = st.notes;
      notes.addEventListener("input", () => { st.notes = notes.value; touch(); });
      const sugg = h("div", { class: "suggestions", "aria-live": "polite" });
      async function showSugg() {
        let list = [];
        try { list = await call("topic_suggestions", { subjectId: st.subject_id }); } catch { /* Vorschläge sind optional */ }
        const fresh = list.filter((t) => !st.topics.some((x) => x.toLowerCase() === t.toLowerCase()));
        sugg.replaceChildren(fresh.length === 0 ? h("p", { class: "hint" }, "Keine Vorschläge, weil im Material dieses Fachs nichts Passendes steht.")
          : h("div", {}, h("p", { class: "hint" }, `Vorschläge aus deinem Material (${subjectName(st.subject_id)}), Klick übernimmt:`),
            h("div", { class: "row" }, fresh.map((t) => h("button", { type: "button", class: "chip suggest", onclick: () => { tags.add(t); tags.input.focus(); } }, `+ ${t}`)))));
      }
      const paste = h("textarea", { id: "a-paste", rows: "4", placeholder: "Themenzettel hier einfügen, eine Zeile pro Thema", "aria-label": "Themenzettel als Text" });
      body = [h("div", { class: "form" }, h("label", { for: "a-topic-input" }, "Themen"), tags.el),
        sugg,
        h("div", { class: "form" }, h("label", { for: "a-notes" }, "Was weißt du über die Arbeit?"), notes),
        h("details", { class: "more" }, h("summary", {}, "Themenzettel als Text übernehmen"),
          h("p", { class: "hint" }, "Ein Foto oder eine Datei kannst du nach dem Speichern über „Foto hinzufügen“ in der Arbeit einlesen."),
          paste, h("button", { type: "button", id: "a-paste-go", onclick: () => { tags.add(paste.value); paste.value = ""; } }, "Als Themen übernehmen")),
        err];
      showSugg();
    } else {
      body = [h("dl", { class: "summary" },
        h("dt", {}, "Fach"), h("dd", {}, subjectName(st.subject_id)),
        h("dt", {}, "Art"), h("dd", {}, kindLabel(st.kind)),
        h("dt", {}, "Titel"), h("dd", { id: "sum-title" }, st.title || "–"),
        h("dt", {}, "Datum"), h("dd", {}, st.due_date ? new Date(`${st.due_date}T12:00:00`).toLocaleDateString("de-DE") : "ohne Datum"),
        h("dt", {}, "Themen"), h("dd", { id: "sum-topics" }, st.topics.length ? st.topics.join(", ") : "noch keine, du kannst sie später ergänzen"),
        h("dt", {}, "Hinweise"), h("dd", {}, st.notes.trim() || "–")), err];
    }
    const back = st.step > 1 && h("button", { type: "button", id: "aback", onclick: () => { st.step -= 1; draw(); } }, "Zurück");
    const forward = st.step < 3 && h("button", { type: "button", class: a ? "" : "primary", id: "anext", onclick: () => next(err) }, "Weiter");
    const saveBtn = (a || st.step === 3) && h("button", { type: "button", class: "primary", id: "asave", onclick: (e) => submit(err, e.currentTarget) }, "Speichern");
    nav = h("div", { class: "row end" },
      h("button", { type: "button", id: "acancel", onclick: () => { if (!a && !dirty) clearDraft(); onCancel(); } }, "Abbrechen"), back, forward, saveBtn);
    root.replaceChildren(h("h2", {}, a ? "Arbeit bearbeiten" : "Neue Arbeit"),
      saved && st.step === 1 && !dirty && h("p", { class: "hint", id: "a-restored", role: "status" }, "Dein Entwurf von vorhin ist wieder da. ",
        h("button", { type: "button", class: "link", id: "a-discard-draft", onclick: () => { clearDraft(); Object.assign(st, { title: "", kind: "klassenarbeit", due_date: "", notes: "", topics: [] }); draw(); } }, "Verwerfen")),
      steps(), h("div", { class: "form step" }, ...body), nav);
    (root.querySelector(st.step === 1 ? "#a-title" : st.step === 2 ? "#a-topic-input" : "#asave"))?.focus();
  }

  function next(err) {
    if (st.step === 1 && !validateBasics(err)) return;
    st.step = Math.min(3, st.step + 1);
    draw();
  }

  root.addEventListener("keydown", (e) => { if (e.key === "Escape") { e.preventDefault(); if (!a && !dirty) clearDraft(); onCancel(); } });
  draw();
  return root;
}

function readDraft() {
  try { const d = JSON.parse(localStorage.getItem(DRAFT_KEY) ?? "null"); return d && typeof d === "object" && (d.title || d.topics?.length || d.notes) ? d : null; } catch { return null; }
}
function writeDraft(st) { try { localStorage.setItem(DRAFT_KEY, JSON.stringify({ subject_id: st.subject_id, title: st.title, kind: st.kind, due_date: st.due_date, notes: st.notes, topics: st.topics })); } catch { /* voll oder gesperrt: kein Entwurf */ } }
function clearDraft() { try { localStorage.removeItem(DRAFT_KEY); } catch { /* egal */ } }
