import { call, friendly } from "../api.js";
import { h, plural } from "../dom.js";

const OUTCOME = {
  new: ["neu", "good"], changed: ["aktualisiert", "good"], unchanged: ["schon vorhanden", "muted"],
  skipped: ["übersprungen", "warn"], failed: ["Fehler", "bad"],
};
const mb = (b) => `${(b / 1048576).toFixed(1)} MB`;
let unlisten = null;

export async function render(root, nav) {
  unlisten?.(); unlisten = null;
  root.replaceChildren(
    h("h1", {}, "Material"),
    h("p", { class: "lead" }, "Lege hier dein Lernmaterial ab: PDFs, Word-Dateien, Folien, Texte. LearnBro liest den Text und merkt sich, woher er stammt."));
  let subjects = [];
  try { subjects = await call("list_subjects"); } catch (e) { root.append(err(e)); return; }

  const stage = h("div", {});
  const drop = h("div", { class: "card dropzone", tabindex: "0", role: "group", "aria-label": "Datei oder Ordner hinzufügen" },
    h("div", { class: "drop-icon", "aria-hidden": "true" }, "📥"),
    h("h2", {}, "Datei oder Ordner hierher ziehen"),
    h("p", { class: "hint" }, "oder auswählen:"),
    h("div", { class: "row" },
      h("button", { class: "primary", onclick: () => pick(false) }, "Datei wählen …"),
      h("button", { onclick: () => pick(true) }, "Ordner wählen …")),
    h("p", { class: "hint" }, "Unterordner werden mitgenommen. Erlaubt: PDF, Word, PowerPoint, Text, Markdown, ODT."));
  root.append(drop, stage, moodleNote());

  async function pick(folder) {
    try {
      const path = await call("pick_path", { folder });
      if (path) await choose(path);
    } catch (e) { stage.replaceChildren(err(e)); }
  }

  try {
    const ev = window.__TAURI__?.event;
    if (ev) {
      unlisten = await ev.listen("tauri://drag-drop", (e) => { const p = e.payload?.paths?.[0]; if (p) choose(p); });
      await ev.listen("tauri://drag-enter", () => drop.classList.add("over"));
      await ev.listen("tauri://drag-leave", () => drop.classList.remove("over"));
    }
  } catch { /* ohne Ziehen-und-Ablegen geht es trotzdem */ }

  async function choose(path) {
    drop.classList.remove("over");
    let p;
    try { p = await call("import_preview", { path }); } catch (e) { stage.replaceChildren(err(e)); return; }
    stage.replaceChildren(preview(path, p));
    stage.scrollIntoView?.({ block: "nearest" });
  }

  function preview(path, p) {
    const names = subjects.map((s) => s.name);
    const select = h("select", { id: "subject", "aria-label": "Fach" },
      names.map((n) => h("option", { value: n }, n)), h("option", { value: "" }, "Neues Fach …"));
    const newName = h("input", { type: "text", id: "newsubject", placeholder: "Name des Fachs, z. B. LF7", "aria-label": "Neues Fach" });
    const exam = h("input", { type: "checkbox", id: "exam" });
    const toggle = () => { newName.hidden = select.value !== ""; };
    select.addEventListener("change", toggle);
    if (names.length === 0) select.value = "";
    toggle();
    const go = h("button", { class: "primary big", disabled: p.importable.length === 0, onclick: () => run() }, `${plural(p.importable.length, "Datei", "Dateien")} importieren`);
    async function run() {
      const subject = select.value || newName.value.trim();
      if (!subject) { newName.focus(); newName.classList.add("invalid"); return; }
      go.disabled = true; go.textContent = "Importiere … das kann bei großen PDFs etwas dauern";
      try {
        const r = await call("import_run", { path, subject, exam: exam.checked });
        stage.replaceChildren(result(r, subject));
      } catch (e) { stage.replaceChildren(err(e)); }
    }
    return h("section", { class: "card" },
      h("h2", {}, "Vorschau"),
      h("p", { class: "hint" }, h("code", {}, path)),
      p.importable.length > 0
        ? h("p", {}, `${plural(p.importable.length, "Datei wird", "Dateien werden")} importiert (${mb(p.total_bytes)}).`)
        : h("p", { class: "error" }, "Hier ist nichts, was LearnBro lesen kann."),
      p.skipped.length > 0 && h("details", {}, h("summary", {}, `${plural(p.skipped.length, "Datei wird", "Dateien werden")} übersprungen`),
        h("ul", {}, p.skipped.map((s) => h("li", {}, h("b", {}, s.title), ": ", s.reason)))),
      h("h2", {}, "In welches Fach?"),
      h("div", { class: "row" }, select, newName),
      h("label", { class: "check" }, exam, " Das ist eine Prüfung (IHK-Vorlage), keine Lernunterlage"),
      h("div", { class: "row end" }, go));
  }

  function result(r, subject) {
    const count = (o) => r.entries.filter((e) => e.outcome === o).length;
    const fine = count("new") + count("changed");
    return h("section", { class: "card" },
      h("h2", {}, fine > 0 ? "Fertig ✓" : "Nichts Neues"),
      h("p", {}, `${count("new")} neu, ${count("changed")} aktualisiert, ${count("unchanged")} schon vorhanden, ${count("skipped")} übersprungen, ${count("failed")} Fehler. Fach: „${subject}“.`),
      h("ul", { class: "result" }, r.entries.map((e) => {
        const [label, tone] = OUTCOME[e.outcome];
        return h("li", {}, h("span", { class: `tag ${tone}` }, label), " ", h("b", {}, e.title), e.detail && h("span", { class: "hint" }, ` – ${e.detail}`));
      })),
      r.ignored.length > 0 && h("p", { class: "hint" }, "Nicht beachtet: ", r.ignored.join("; ")),
      h("div", { class: "row end" },
        h("button", { onclick: () => render(root, nav) }, "Weiteres Material"),
        h("button", { class: "primary", onclick: () => nav.go("heute") }, "Zur Startseite")));
  }
}

function moodleNote() {
  return h("p", { class: "hint note" }, "Moodle-Kurs importieren: Das geht aktuell mit dem Befehl ", h("code", {}, "learnbro import moodle"), ". Die Anmeldung in dieser Oberfläche folgt.");
}

function err(e) { return h("p", { class: "error", role: "alert" }, friendly(e)); }
