// Arbeiten: Klassenarbeit, Test, Klausur, Zwischen- und Abschlussprüfung vorbereiten. Nach Datum sortiert, mit Countdown.
import { call, friendly, tzOffsetSecs } from "../api.js";
import { errorBox } from "../errors.js";
import { h, toast } from "../dom.js";
import { assistant } from "../arbeit-assistent.js";

let wizard = null;

export const countdown = (d) => (d == null ? "ohne Datum" : d === 0 ? "heute" : d === 1 ? "morgen" : d > 1 ? `in ${d} Tagen` : d === -1 ? "gestern" : `vor ${-d} Tagen`);
const fmtDate = (iso) => (iso ? new Date(`${iso}T12:00:00`).toLocaleDateString("de-DE", { weekday: "short", day: "2-digit", month: "2-digit", year: "numeric" }) : "");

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
      a.notes && h("p", { class: "hint" }, a.notes),
      h("div", { class: "row" }, h("button", { onclick: () => edit(a) }, "Bearbeiten"), h("button", { class: "link", onclick: () => ask(a) }, "Löschen"))))));
  }

  function ask(a) {
    const li = box.querySelector(`[data-id="${a.id}"]`);
    li.append(h("div", { class: "row", role: "alert" }, `„${a.title}“ wirklich löschen?`,
      h("button", { class: "primary", id: "adel", onclick: async () => { try { if (wizard?.id === a.id) { wizard.stop(); wizard = null; } await call("assessment_delete", { id: a.id }); toast("Gelöscht."); load(); } catch (e) { toast(friendly(e)); } } }, "Ja, löschen"),
      h("button", { onclick: load }, "Abbrechen")));
  }

  async function edit(a) {
    if (subjects.length === 0) { toast("Lege zuerst ein Fach an."); return; }
    if (wizard) { await wizard.flush(); load(); }
    wizard = assistant(formBox, { subjects, a, subjectId: filter.value || null,
      onClose: () => { wizard = null; formBox.replaceChildren(); load(); } });
  }
  await load();
}

/** Beim Verlassen der Seite noch offene Eingaben speichern. */
export const leave = () => wizard?.flush();
