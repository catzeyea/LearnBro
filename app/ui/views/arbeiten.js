// Arbeiten: Klassenarbeit, Test, Klausur, Zwischen- und Abschlussprüfung vorbereiten. Nach Datum sortiert, mit Countdown.
import { call, friendly, tzOffsetSecs } from "../api.js";
import { errorBox } from "../errors.js";
import { h, toast } from "../dom.js";

const KINDS = [["klassenarbeit", "Klassenarbeit"], ["test", "Test"], ["klausur", "Klausur"], ["zwischenpruefung", "Zwischenprüfung"], ["abschlusspruefung", "Abschlussprüfung"]];

export const countdown = (d) => (d == null ? "ohne Datum" : d === 0 ? "heute" : d === 1 ? "morgen" : d > 1 ? `in ${d} Tagen` : d === -1 ? "gestern" : `vor ${-d} Tagen`);
const fmtDate = (iso) => (iso ? new Date(`${iso}T12:00:00`).toLocaleDateString("de-DE", { weekday: "short", day: "2-digit", month: "2-digit", year: "numeric" }) : "");

export async function render(root, nav) {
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
      a.notes && h("p", { class: "hint" }, a.notes),
      h("div", { class: "row" }, h("button", { onclick: () => edit(a) }, "Bearbeiten"), h("button", { class: "link", onclick: () => ask(a) }, "Löschen"))))));
  }

  function ask(a) {
    const li = box.querySelector(`[data-id="${a.id}"]`);
    li.append(h("div", { class: "row", role: "alert" }, `„${a.title}“ wirklich löschen?`,
      h("button", { class: "primary", id: "adel", onclick: async () => { try { await call("assessment_delete", { id: a.id }); toast("Gelöscht."); load(); } catch (e) { toast(friendly(e)); } } }, "Ja, löschen"),
      h("button", { onclick: load }, "Abbrechen")));
  }

  function edit(a) {
    if (subjects.length === 0) { toast("Lege zuerst ein Fach an."); return; }
    const subj = h("select", { id: "a-subj", "aria-label": "Fach" }, subjects.map((s) => h("option", { value: s.id }, s.name)));
    subj.value = a?.subject_id ?? (filter.value || subjects[0].id);
    const title = h("input", { type: "text", id: "a-title", value: a?.title ?? "", placeholder: "z. B. Klassenarbeit 2" });
    const kind = h("select", { id: "a-kind", "aria-label": "Art" }, KINDS.map(([v, l]) => h("option", { value: v }, l)));
    kind.value = a?.kind ?? "klassenarbeit";
    const date = h("input", { type: "date", id: "a-date", value: a?.due_date ?? "" });
    const topics = h("textarea", { id: "a-topics", rows: "3", placeholder: "Ein Thema pro Zeile oder mit Komma getrennt" });
    topics.value = (a?.topics ?? []).join("\n");
    const notes = h("textarea", { id: "a-notes", rows: "3", placeholder: "Hinweise, z. B. was die Lehrkraft gesagt hat" });
    notes.value = a?.notes ?? "";
    const err = h("p", { class: "error", role: "alert", hidden: true });
    const save = async () => {
      err.hidden = true;
      const input = { subject_id: subj.value, title: title.value, kind: kind.value, due_date: date.value || null, notes: notes.value, status: a?.status ?? null,
        topics: topics.value.split(/[\n,;]/).map((t) => t.trim()).filter(Boolean) };
      try {
        if (a) await call("assessment_update", { id: a.id, input }); else await call("assessment_create", { input });
        formBox.replaceChildren(); toast("Gespeichert."); load();
      } catch (e) { err.textContent = friendly(e); err.hidden = false; title.focus(); }
    };
    formBox.replaceChildren(h("section", { class: "card", "aria-label": a ? "Arbeit bearbeiten" : "Neue Arbeit" }, h("h2", {}, a ? "Arbeit bearbeiten" : "Neue Arbeit"),
      h("div", { class: "form grid" },
        h("label", { class: "field" }, h("span", { class: "lbl" }, "Fach"), subj), h("label", { class: "field" }, h("span", { class: "lbl" }, "Art"), kind),
        h("label", { class: "field" }, h("span", { class: "lbl" }, "Titel"), title), h("label", { class: "field" }, h("span", { class: "lbl" }, "Datum (optional)"), date)),
      h("div", { class: "form" }, h("label", {}, "Themen", topics), h("label", {}, "Hinweise", notes)), err,
      h("div", { class: "row end" }, h("button", { onclick: () => formBox.replaceChildren() }, "Abbrechen"), h("button", { class: "primary", id: "asave", onclick: save }, "Speichern"))));
    title.focus();
  }
  await load();
}
