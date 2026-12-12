import { call, friendly } from "../api.js";
import { errorBox } from "../errors.js";
import { fixSubject, h, plural, toast } from "../dom.js";
import { progress } from "../progress.js";

const OUTCOME = {
  new: ["neu", "good"], changed: ["aktualisiert", "good"], unchanged: ["schon vorhanden", "muted"],
  skipped: ["übersprungen", "warn"], failed: ["Fehler", "bad"],
};
const STATUS = { parsed: ["gelesen", "good"], skipped: ["übersprungen", "warn"], error: ["Fehler", "bad"], new: ["wartet", "muted"] };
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
  const moodle = h("section", { class: "card" });
  const library = h("section", { class: "card" });
  root.append(drop, stage, moodle, library);
  renderMoodle();
  renderLibrary();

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

  async function renderLibrary() {
    if (subjects.length === 0) return;
    const select = h("select", { "aria-label": "Fach" }, subjects.map((s) => h("option", { value: s.id }, s.name)));
    fixSubject(nav, select);
    const body = h("div", {});
    const sync = h("div", { "aria-live": "polite" });
    library.replaceChildren(h("h2", {}, "Was LearnBro gelesen hat"),
      h("p", { class: "hint" }, "Prüfe hier, ob dein Material richtig angekommen ist. Ein Klick auf einen Namen zeigt den gelesenen Text."),
      h("div", { class: "row" }, select, h("button", { onclick: () => check() }, "Auf neue Moodle-Dateien prüfen")), sync, body);

    const load = async () => {
      sync.replaceChildren();
      let rows;
      try { rows = await call("material_list", { subjectId: select.value }); } catch (e) { body.replaceChildren(err(e)); return; }
      if (rows.length === 0) { body.replaceChildren(h("p", { class: "hint" }, "In diesem Fach liegt noch nichts.")); return; }
      body.replaceChildren(h("table", {}, h("thead", {}, h("tr", {}, h("th", {}, "Material"), h("th", {}, "Stand"), h("th", { class: "num" }, "Textstücke"))),
        h("tbody", {}, rows.map((r) => {
          const [label, tone] = STATUS[r.status] ?? [r.status, "muted"];
          const preview = h("div", { class: "preview", hidden: true });
          const open = h("button", { class: "link", onclick: async () => {
            if (!preview.hidden) { preview.hidden = true; return; }
            try { preview.textContent = (await call("material_preview", { itemId: r.id })) || "Kein Text gelesen."; } catch (e) { preview.textContent = friendly(e); }
            preview.hidden = false;
          } }, r.title);
          return h("tr", {}, h("td", {}, open, r.section && h("span", { class: "hint" }, ` · ${r.section}`), preview),
            h("td", {}, h("span", { class: `tag ${tone}`, title: r.reason ?? "" }, label), r.reason && h("div", { class: "hint" }, r.reason)),
            h("td", { class: "num" }, r.chunks));
        }))));
    };
    const check = async () => {
      sync.replaceChildren(h("p", { class: "hint" }, "Prüfe Moodle …"));
      try {
        const r = await call("moodle_check", { subjectId: select.value });
        if (r.no_course) { sync.replaceChildren(h("p", { class: "hint" }, "Dieses Fach ist mit keinem Moodle-Kurs verknüpft. Importiere den Kurs oben, dann geht der Abgleich.")); return; }
        if (r.new.length + r.changed.length === 0) { sync.replaceChildren(h("p", { class: "ok" }, "✓ Alles aktuell, es gibt nichts Neues.")); return; }
        const take = h("button", { class: "primary", onclick: async () => {
          take.disabled = true; take.textContent = "Übernehme …";
          const pr = progress({ title: "Lade neue und geänderte Dateien …" }); stage.replaceChildren(pr.el);
          try { const u = await call("moodle_update", { subjectId: select.value }); pr.stop(); stage.replaceChildren(result(u, select.selectedOptions[0].text)); sync.replaceChildren(); load(); }
          catch (e) { pr.stop(); sync.replaceChildren(err(e)); }
        } }, "Jetzt übernehmen");
        sync.replaceChildren(h("p", {}, `${plural(r.new.length, "neue Datei", "neue Dateien")}, ${plural(r.changed.length, "geänderte Datei", "geänderte Dateien")}:`),
          h("ul", {}, [...r.new.map((t) => h("li", {}, "neu: ", t)), ...r.changed.map((t) => h("li", {}, "geändert: ", t))]), take);
      } catch (e) { sync.replaceChildren(err(e)); }
    };
    select.addEventListener("change", load);
    load();
  }

  async function renderMoodle() {
    let st;
    try { st = await call("moodle_status"); } catch (e) { moodle.replaceChildren(err(e)); return; }
    if (!st.logged_in) return moodleLogin(st);
    const list = h("div", {});
    moodle.replaceChildren(h("h2", {}, "Moodle-Kurs importieren"),
      h("p", { class: "hint" }, `Angemeldet als ${st.username} bei ${st.base_url}`),
      list,
      h("div", { class: "row end" }, h("button", { class: "link", onclick: async () => { await call("moodle_logout"); renderMoodle(); } }, "Abmelden")));
    list.replaceChildren(h("p", { class: "hint" }, "Kurse werden geladen …"));
    try {
      const courses = await call("moodle_courses");
      if (courses.length === 0) { list.replaceChildren(h("p", {}, "Keine Kurse gefunden.")); return; }
      list.replaceChildren(h("ul", { class: "plain" }, courses.map((c) => h("li", { class: "course" },
        h("div", {}, h("b", {}, c.name), c.fullname && c.fullname !== c.name && h("div", { class: "hint" }, c.fullname)),
        h("button", { onclick: (ev) => importCourse(c, ev.target) }, "Importieren")))));
    } catch (e) { list.replaceChildren(err(e), h("p", { class: "hint" }, "Bei einem abgelaufenen Zugang hilft Abmelden und neu anmelden.")); }
  }

  async function importCourse(c, btn) {
    const subject = c.name; // Kurzname des Kurses wird das Fach (gleicher Name = gleiches Fach)
    btn.disabled = true; btn.textContent = "Importiere …";
    const pr = progress({ title: `Kurs „${c.name}“ wird importiert …`, note: "Dateien werden von Moodle geladen und gelesen. Das kann einige Minuten dauern." });
    stage.replaceChildren(pr.el);
    try {
      const r = await call("moodle_import", { courseId: c.id, subject });
      pr.stop();
      stage.replaceChildren(result(r, subject));
      stage.scrollIntoView?.({ block: "nearest" });
      subjects = await call("list_subjects");
    } catch (e) { pr.stop(); stage.replaceChildren(err(e)); }
    btn.disabled = false; btn.textContent = "Importieren";
  }

  function moodleLogin(st) {
    const url = h("input", { type: "text", id: "murl", value: st.base_url, "aria-label": "Moodle-Adresse" });
    const user = h("input", { type: "text", id: "muser", value: st.username, autocomplete: "username", "aria-label": "Benutzername" });
    const pw = h("input", { type: "password", id: "mpw", autocomplete: "current-password", "aria-label": "Passwort" });
    const msg = h("p", { "aria-live": "polite" });
    const go = h("button", { class: "primary" }, "Anmelden");
    const submit = async () => {
      go.disabled = true; msg.className = "hint"; msg.textContent = "Melde an …";
      try {
        const site = await call("moodle_login", { baseUrl: url.value, username: user.value, password: pw.value });
        pw.value = "";
        toast(`Angemeldet bei ${site}`);
        renderMoodle();
      } catch (e) { pw.value = ""; msg.className = "error"; msg.textContent = friendly(e); go.disabled = false; }
    };
    go.addEventListener("click", submit);
    pw.addEventListener("keydown", (e) => { if (e.key === "Enter") submit(); });
    moodle.replaceChildren(h("h2", {}, "Moodle-Kurs importieren"),
      h("p", { class: "hint" }, "Melde dich einmal an. Dein Passwort wird nur dafür benutzt und nirgends gespeichert, nur ein Zugangs-Token im Schlüsselbund deines Systems. LearnBro liest nur, es ändert nichts in Moodle."),
      h("div", { class: "form" },
        h("label", {}, "Moodle-Adresse", url), h("label", {}, "Benutzername (nicht E-Mail)", user), h("label", {}, "Passwort", pw)),
      h("div", { class: "row end" }, go), msg);
  }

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
    const fixedName = subjects.find((s) => s.id === nav.subject)?.name;
    if (fixedName) { select.value = fixedName; select.hidden = true; }
    toggle();
    const go = h("button", { class: "primary big", disabled: p.importable.length === 0, onclick: () => run() }, `${plural(p.importable.length, "Datei", "Dateien")} importieren`);
    async function run() {
      const subject = select.value || newName.value.trim();
      if (!subject) { newName.focus(); newName.classList.add("invalid"); return; }
      go.disabled = true;
      const pr = progress({ title: "Importiere Dateien …", note: "Das kann bei großen PDFs etwas dauern." });
      stage.replaceChildren(pr.el);
      try {
        const r = await call("import_run", { path, subject, exam: exam.checked });
        pr.stop(); stage.replaceChildren(result(r, subject));
      } catch (e) { pr.stop(); stage.replaceChildren(err(e)); }
      go.disabled = false;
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


function err(e) { return errorBox(e); }
