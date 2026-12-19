// Fächer: Liste mit Fortschritt, anlegen, umbenennen, löschen (nur leere Fächer).
import { call, friendly, tzOffsetSecs } from "../api.js";
import { emptyState } from "../components/ui.js";
import { h, plural, toast } from "../dom.js";
import { errorBox } from "../errors.js";

export async function render(root, nav) {
  root.replaceChildren(h("h1", {}, "Fächer"),
    h("p", { class: "lead" }, "Jedes Fach hat eine eigene Seite mit Material, Lernzetteln, Karten, Fragen und Prüfungen."));
  let home;
  try { home = await call("home", { tzOffsetSecs: tzOffsetSecs() }); } catch (e) { root.append(errorBox(e, nav)); return; }
  const input = h("input", { type: "text", id: "newfach", placeholder: "Name, z. B. LF7 Netzwerke", "aria-label": "Neues Fach" });
  const add = async () => {
    try {
      const s = await call("subject_create", { name: input.value });
      await nav.refreshSubjects?.();
      nav.goSubject(s.id, "material");
    } catch (e) { toast(friendly(e)); input.classList.add("invalid"); input.focus(); }
  };
  input.addEventListener("keydown", (e) => { if (e.key === "Enter") add(); });
  input.addEventListener("input", () => input.classList.remove("invalid"));
  root.append(h("section", { class: "card" }, h("h2", {}, "Neues Fach"), h("div", { class: "row" }, input, h("button", { class: "primary", id: "addfach", onclick: add }, "Anlegen"))));
  if (home.subjects.length === 0) {
    root.append(emptyState("Noch kein Fach", "Lege oben dein erstes Fach an oder importiere Material, dabei entsteht das Fach von selbst.", { label: "Fach anlegen", onclick: () => input.focus() }));
    return;
  }
  root.append(h("ul", { class: "sheetlist", id: "fachlist" }, home.subjects.map((s) => row(s, nav, root))));
}

function row(s, nav, root) {
  const li = h("li", { class: "card fachrow", "data-id": s.id });
  const view = () => {
    li.replaceChildren(h("a", { class: "fachlink", href: `#fach/${encodeURIComponent(s.id)}/fragen` }, h("b", {}, s.name)),
      h("span", { class: "hint" }, `${plural(s.items, "Material", "Materialien")} · ${plural(s.cards, "Karte", "Karten")}${s.due ? ` · ${s.due} fällig` : ""}`),
      h("span", { class: "row" },
        h("button", { class: "link", "aria-label": `${s.name} umbenennen`, onclick: edit }, "Umbenennen"),
        h("button", { class: "link", "aria-label": `${s.name} löschen`, onclick: ask }, "Löschen")));
  };
  const edit = () => {
    const input = h("input", { type: "text", value: s.name, "aria-label": "Neuer Name" });
    const save = async () => {
      try { await call("subject_rename", { subjectId: s.id, name: input.value }); toast("Umbenannt."); await nav.refreshSubjects?.(); render(root, nav); }
      catch (e) { toast(friendly(e)); }
    };
    input.addEventListener("keydown", (e) => { if (e.key === "Enter") save(); if (e.key === "Escape") view(); });
    li.replaceChildren(input, h("button", { class: "primary", onclick: save }, "Speichern"), h("button", { onclick: view }, "Abbrechen"));
    input.focus(); input.select();
  };
  const ask = () => {
    li.replaceChildren(h("span", {}, `„${s.name}“ wirklich löschen? Das geht nur bei leeren Fächern.`),
      h("button", { class: "primary", id: "delete-yes", onclick: async () => {
        try { await call("subject_delete", { subjectId: s.id }); toast("Gelöscht."); await nav.refreshSubjects?.(); render(root, nav); }
        catch (e) { toast(friendly(e)); view(); }
      } }, "Ja, löschen"), h("button", { onclick: view }, "Abbrechen"));
  };
  view();
  return li;
}
