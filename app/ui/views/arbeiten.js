// Arbeiten: Klassenarbeit, Test, Klausur, Zwischen- und Abschlussprüfung vorbereiten. Nach Datum sortiert, mit Countdown.
// Anlegen und Bearbeiten läuft über einen Assistenten in 3 Schritten, der laufend als Entwurf speichert (#128).
import { call, friendly, tzOffsetSecs } from "../api.js";
import { errorBox } from "../errors.js";
import { h, toast } from "../dom.js";

const KINDS = [["klassenarbeit", "Klassenarbeit"], ["test", "Test"], ["klausur", "Klausur"], ["zwischenpruefung", "Zwischenprüfung"], ["abschlusspruefung", "Abschlussprüfung"]];
const STEPS = ["Fach und Termin", "Themen und Infos", "Zusammenfassung"];
const SAVE_DELAY = 600;

export const countdown = (d) => (d == null ? "ohne Datum" : d === 0 ? "heute" : d === 1 ? "morgen" : d > 1 ? `in ${d} Tagen` : d === -1 ? "gestern" : `vor ${-d} Tagen`);
const fmtDate = (iso) => (iso ? new Date(`${iso}T12:00:00`).toLocaleDateString("de-DE", { weekday: "short", day: "2-digit", month: "2-digit", year: "numeric" }) : "");
const kindLabel = (v) => KINDS.find(([k]) => k === v)?.[1] ?? "Arbeit";

// Der offene Assistent (höchstens einer), damit beim Seitenwechsel noch gespeichert wird.
let wizard = null;

export async function leave() {
  await wizard?.flush();
  wizard = null;
}

export async function render(root, nav) {
  wizard = null;
  root.replaceChildren(h("h1", {}, "Arbeiten"),
    h("p", { class: "lead" }, "Bereite jede Art von Arbeit vor: Klassenarbeit, Test, Klausur, Zwischen- oder Abschlussprüfung. Trage Datum und Themen ein, den Rest erledigst du Schritt für Schritt."));
  let subjects, list;
  try { subjects = await call("list_subjects"); } catch (e) { root.append(errorBox(e, nav)); return; }
  const filter = h("select", { id: "af", "aria-label": "Fach filtern" }, h("option", { value: "" }, "Alle Fächer"), subjects.map((s) => h("option", { value: s.id }, s.name)));
  const box = h("div", { id: "alist" });
  const formBox = h("div", {});
  const bar = h("div", { class: "row" }, h("label", {}, "Fach: "), filter,
    h("button", { class: "primary", id: "anew", onclick: () => edit(null) }, "Neue Arbeit"),
    h("button", { onclick: () => nav.go("pruefung") }, "Prüfung üben"));
  root.append(bar, formBox, box);
  filter.addEventListener("change", load);

  async function load() {
    try { list = await call("assessment_list", { subjectId: filter.value || null, tzOffsetSecs: tzOffsetSecs() }); }
    catch (e) { box.replaceChildren(errorBox(e, nav)); return; }
    if (list.length === 0) {
      box.replaceChildren(h("div", { class: "card empty" }, h("h2", {}, "Noch keine Arbeit"),
        h("p", {}, subjects.length === 0 ? "Lege zuerst ein Fach an oder importiere Material, dann kannst du hier eine Arbeit vorbereiten." : "Lege eine Arbeit mit Datum und Themen an. Du siehst dann, wie viele Tage noch bleiben, und kannst gezielt dafür lernen."),
        subjects.length > 0 && h("button", { class: "primary", onclick: () => edit(null) }, "Erste Arbeit anlegen")));
      return;
    }
    box.replaceChildren(h("ul", { class: "sheetlist" }, list.map((a) => h("li", { class: "card arbeit", "data-id": a.id },
      h("div", { class: "row" }, h("h2", {}, a.title), h("span", { class: `tag ${a.days_left != null && a.days_left <= 7 && a.days_left >= 0 ? "warn" : "muted"}` }, countdown(a.days_left))),
      h("p", { class: "hint" }, `${a.kind_label} · ${a.subject}${a.due_date ? ` · ${fmtDate(a.due_date)}` : ""} · ${a.status}`),
      a.topics.length > 0 && h("div", { class: "row" }, a.topics.map((t) => h("span", { class: "chip" }, t))),
      a.notes && h("p", { class: "hint notes" }, a.notes),
      h("div", { class: "row" }, h("button", { onclick: () => edit(a) }, "Bearbeiten"), h("button", { class: "link", onclick: () => ask(a) }, "Löschen"))))));
  }

  function ask(a) {
    const li = box.querySelector(`[data-id="${a.id}"]`);
    li.append(h("div", { class: "row", role: "alert" }, `„${a.title}“ wirklich löschen?`,
      h("button", { class: "primary", id: "adel", onclick: async () => {
        try {
          if (wizard?.id() === a.id) { await wizard.discard(); wizard = null; formBox.replaceChildren(); }
          await call("assessment_delete", { id: a.id }); toast("Gelöscht."); load();
        } catch (e) { toast(friendly(e)); }
      } }, "Ja, löschen"),
      h("button", { onclick: load }, "Abbrechen")));
  }

  async function edit(a) {
    if (subjects.length === 0) { toast("Lege zuerst ein Fach an."); return; }
    await wizard?.flush();
    // Nach dem Speichern kann die Liste neuer sein als der angeklickte Eintrag.
    wizard = openWizard((a && list.find((x) => x.id === a.id)) ?? a);
  }

  function openWizard(a) {
    let id = a?.id ?? null;
    let step = 0;
    let tags = [...(a?.topics ?? [])];
    let sheetTopics = [];
    let material = [];
    let dirty = false;
    let finalStatus = null;
    let discarded = false;
    let timer;
    let chain = Promise.resolve(true);
    let titleTouched = !!a;

    const subj = h("select", { id: "a-subj", "aria-label": "Fach" }, subjects.map((s) => h("option", { value: s.id }, s.name)));
    subj.value = a?.subject_id ?? (filter.value || subjects[0].id);
    const kind = h("select", { id: "a-kind", "aria-label": "Art" }, KINDS.map(([v, l]) => h("option", { value: v }, l)));
    kind.value = a?.kind ?? "klassenarbeit";
    const title = h("input", { type: "text", id: "a-title", value: a?.title ?? kindLabel(kind.value), placeholder: "z. B. Klassenarbeit 2" });
    const date = h("input", { type: "date", id: "a-date", value: a?.due_date ?? "" });
    const tagInput = h("input", { type: "text", id: "a-topic", placeholder: "Thema eingeben und Enter drücken" });
    const tagList = h("div", { class: "row", id: "a-tags" });
    const suggestions = h("div", { id: "a-suggest" });
    const notes = h("textarea", { id: "a-notes", rows: "8", placeholder: "z. B. was die Lehrkraft gesagt hat, Stichworte, Seitenzahlen, erlaubte Hilfsmittel" });
    notes.value = a?.notes ?? "";
    const importBtn = h("button", { type: "button", id: "a-import", onclick: () => importSheet() }, "Themenzettel importieren …");
    const summary = h("div", { id: "a-summary" });
    const err = h("p", { class: "error", role: "alert", hidden: true });
    const state = h("span", { class: "hint", id: "a-state", "aria-live": "polite" });

    const showError = (text) => { err.textContent = text; err.hidden = !text; };

    // ---------- Speichern ----------
    const input = () => ({
      subject_id: subj.value, title: title.value.trim() || kindLabel(kind.value), kind: kind.value, due_date: date.value || null,
      notes: notes.value, status: finalStatus, topics: [...tags],
    });
    // Nacheinander speichern, sonst würde dieselbe neue Arbeit zweimal angelegt.
    function save() {
      clearTimeout(timer);
      chain = chain.then(async () => {
        if (!dirty || discarded) return true;
        dirty = false;
        try {
          if (id) await call("assessment_update", { id, input: input() });
          else id = await call("assessment_create", { input: input() });
          state.textContent = !a || a.status === "entwurf" ? "Als Entwurf gespeichert." : "Gespeichert.";
          await load();
          return true;
        } catch (e) { dirty = true; state.textContent = ""; showError(friendly(e)); return false; }
      });
      return chain;
    }
    function touch() {
      dirty = true;
      showError("");
      state.textContent = "";
      clearTimeout(timer);
      timer = setTimeout(save, SAVE_DELAY);
    }

    // ---------- Themen ----------
    const has = (t) => tags.some((x) => x.toLowerCase() === t.toLowerCase());
    function addTags(text) {
      for (const t of text.split(/[\n,;]/).map((x) => x.trim()).filter(Boolean)) {
        if (!has(t)) { tags.push(t); touch(); }
      }
      drawTags();
    }
    function commitTag() {
      if (!tagInput.value.trim()) return;
      addTags(tagInput.value);
      tagInput.value = "";
    }
    function drawTags() {
      tagList.replaceChildren(tags.map((t) => h("span", { class: "chip" }, t,
        h("button", { type: "button", class: "chip-x", "aria-label": `Thema ${t} entfernen`, onclick: () => { tags = tags.filter((x) => x !== t); touch(); drawTags(); tagInput.focus(); } }, "×"))));
      drawSuggestions();
    }
    function drawSuggestions() {
      const group = (label, items) => {
        const open = items.filter((t) => !has(t));
        return open.length > 0 && h("div", {}, h("p", { class: "hint" }, label),
          h("div", { class: "row" }, open.map((t) => h("button", { type: "button", class: "suggest", onclick: () => { addTags(t); tagInput.focus(); } }, `+ ${t}`))));
      };
      suggestions.replaceChildren(group("Aus dem Themenzettel:", sheetTopics), group("Vorschläge aus deinem Material:", material));
    }
    async function loadSuggestions() {
      const subject = subj.value;
      let found = [];
      try { found = await call("topic_suggestions", { subjectId: subject }); } catch { /* Vorschläge sind nur eine Hilfe */ }
      if (subject !== subj.value) return;
      material = found;
      drawSuggestions();
    }
    async function importSheet() {
      try {
        const path = await call("pick_path", { folder: false });
        if (!path) return;
        importBtn.disabled = true;
        showError("");
        state.textContent = "Lese Themenzettel …";
        const text = (await call("topic_sheet_read", { path })).trim();
        if (discarded) return;
        notes.value = [notes.value.trim(), text].filter(Boolean).join("\n\n");
        // Kurze Zeilen sind meist Themen: zum Anklicken anbieten, nicht ungefragt übernehmen.
        sheetTopics = [...new Set(text.split("\n").map((l) => l.replace(/^\s*(?:[-–•*▪·]|\d+[.)])\s*/, "").trim()).filter((l) => l.length >= 3 && l.length <= 60 && !/[.:!?]$/.test(l)))].slice(0, 30);
        drawSuggestions();
        touch();
        await save();
      } catch (e) { state.textContent = ""; showError(friendly(e)); }
      finally { importBtn.disabled = false; }
    }

    // ---------- Schritte ----------
    function drawSummary() {
      const row = (label, value) => [h("dt", {}, label), h("dd", {}, value)];
      summary.replaceChildren(h("dl", { class: "summary" },
        row("Fach", subj.selectedOptions[0]?.text ?? ""), row("Art", kindLabel(kind.value)), row("Titel", title.value),
        row("Datum", date.value ? fmtDate(date.value) : "ohne Datum"),
        row("Themen", tags.length ? h("div", { class: "row" }, tags.map((t) => h("span", { class: "chip" }, t))) : "noch keine"),
        row("Hinweise", notes.value.trim() ? h("div", { class: "notes" }, notes.value.trim()) : "keine")),
        tags.length === 0 && !notes.value.trim() && h("p", { class: "hint" }, "Tipp: Mit Themen oder Hinweisen kann später gezielt gesucht werden. Du kannst sie auch nachträglich ergänzen."));
    }
    function problem() {
      if (!title.value.trim()) return [title, "Bitte einen Titel eingeben"];
      if (date.validity.badInput) return [date, "Das Datum ist unvollständig. Fülle Tag, Monat und Jahr aus oder lass das Feld leer."];
      return null;
    }
    function go(to) {
      commitTag();
      const bad = to > 0 && problem();
      if (bad) { show(0); showError(bad[1]); bad[0].focus(); return; }
      show(to);
    }
    function show(to) {
      step = to;
      showError("");
      panels.forEach((p, i) => (p.hidden = i !== step));
      marks.forEach((m, i) => (i === step ? m.setAttribute("aria-current", "step") : m.removeAttribute("aria-current")));
      back.hidden = step === 0;
      next.hidden = step === 2;
      finish.hidden = step !== 2;
      if (step === 1) loadSuggestions();
      if (step === 2) drawSummary();
      [title, tagInput, finish][step].focus();
    }
    async function done() {
      finalStatus = !a || a.status === "entwurf" ? "geplant" : null;
      dirty = true;
      if (await save()) { close(); toast("Gespeichert."); }
      else finalStatus = null;
    }
    function close() {
      discarded = true;
      clearTimeout(timer);
      formBox.replaceChildren();
      wizard = null;
    }
    async function flush() {
      commitTag();
      await save();
    }

    const marks = STEPS.map((s, i) => h("li", {}, `${i + 1}. ${s}`));
    const field = (label, control) => h("label", { class: "field" }, h("span", { class: "lbl" }, label), control);
    const panels = [
      h("div", { class: "form grid" }, field("Fach", subj), field("Art", kind), field("Titel", title), field("Datum (optional)", date)),
      h("div", { class: "form" }, h("h3", {}, "Was weißt du über die Arbeit?"),
        field("Themen", tagInput), tagList, suggestions,
        field("Hinweise der Lehrkraft, Stichworte", notes),
        h("div", { class: "row" }, importBtn, h("span", { class: "hint" }, "Text, PDF, Word oder Foto (Texterkennung braucht Tesseract)."))),
      summary,
    ];
    const back = h("button", { type: "button", id: "aback", onclick: () => go(step - 1) }, "Zurück");
    const next = h("button", { type: "button", class: "primary", id: "anext", onclick: () => go(step + 1) }, "Weiter");
    const finish = h("button", { type: "button", class: "primary", id: "asave", onclick: done }, "Fertig");
    const shut = h("button", { type: "button", id: "aclose", onclick: async () => { commitTag(); if (await save()) close(); } }, "Schließen");

    const section = h("section", { class: "card", "aria-label": a ? "Arbeit bearbeiten" : "Neue Arbeit" },
      h("h2", {}, a ? "Arbeit bearbeiten" : "Neue Arbeit"),
      h("ol", { class: "wizsteps" }, marks), panels, err,
      h("div", { class: "row end" }, state, shut, back, next, finish));

    title.addEventListener("input", () => { titleTouched = true; touch(); });
    for (const el of [date, notes]) el.addEventListener("input", touch);
    subj.addEventListener("change", () => { sheetTopics = []; material = []; touch(); });
    kind.addEventListener("change", () => { if (!titleTouched) title.value = kindLabel(kind.value); touch(); });
    section.addEventListener("keydown", (e) => {
      if (e.isComposing) return;
      if (e.key === "Escape" && !e.defaultPrevented) { e.preventDefault(); shut.click(); }
      else if (e.key !== "Enter") return;
      else if (e.ctrlKey || e.metaKey) { e.preventDefault(); if (step === 2) done(); else go(step + 1); }
      else if (e.target === tagInput) { e.preventDefault(); commitTag(); }
      else if (e.target === title || e.target === date) { e.preventDefault(); go(1); }
    });

    formBox.replaceChildren(section);
    drawTags();
    show(0);
    return { flush, id: () => id, discard: async () => { close(); await chain; } };
  }
  await load();
}
