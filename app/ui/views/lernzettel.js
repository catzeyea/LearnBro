import { call, friendly } from "../api.js";
import { fixSubject, h, toast } from "../dom.js";
import { panel } from "../erzeugen.js";
import { errorBox } from "../errors.js";

const fmt = (ts) => new Date(ts * 1000).toLocaleDateString("de-DE");

export async function render(root, nav) {
  root.replaceChildren(h("h1", {}, "Lernzettel"),
    h("p", { class: "lead" }, "Kompakte Zusammenfassungen deines Materials zum Lesen und Ausdrucken. Die KI schreibt sie, jeder Abschnitt nennt seine Quelle."));
  let subjects;
  try { subjects = await call("list_subjects"); } catch (e) { root.append(err(e)); return; }
  if (subjects.length === 0) {
    root.append(h("div", { class: "card empty" }, h("h2", {}, "Noch kein Fach"), h("p", {}, "Importiere zuerst Material."),
      h("button", { class: "primary", onclick: () => nav.go("material") }, "Material hinzufügen")));
    return;
  }
  const select = h("select", { "aria-label": "Fach" }, subjects.map((s) => h("option", { value: s.id }, s.name)));
  if (nav.arg && subjects.some((s) => s.id === nav.arg)) select.value = nav.arg;
  fixSubject(nav, select);
  const list = h("div", {});
  const reader = h("div", {});
  root.append(h("div", { class: "row" }, h("label", {}, "Fach: "), select), list, reader);

  const loadList = async () => {
    reader.replaceChildren();
    let sheets;
    try { sheets = await call("sheet_list", { subjectId: select.value }); } catch (e) { list.replaceChildren(err(e)); return; }
    if (sheets.length === 0) {
      list.replaceChildren(h("div", { class: "card empty" }, h("h2", {}, "Hier gibt es noch keinen Lernzettel"),
        h("p", {}, "Lass dir eines aus deinem Material erzeugen.")));
      list.append(panel({ kind: "sheet", subjects, subjectId: select.value, nav }));
      return;
    }
    list.replaceChildren(h("ul", { class: "sheetlist" }, sheets.map((s) =>
      h("li", {}, h("button", { class: "card pick", onclick: () => open(s.id) },
        h("b", {}, s.title), h("span", { class: "hint" }, `erstellt am ${fmt(s.created_at)}`, s.stale && " · Material hat sich geändert"))))));
    list.append(h("details", { class: "more" }, h("summary", {}, "Weiteren Lernzettel mit KI erzeugen"),
      panel({ kind: "sheet", subjects, subjectId: select.value, nav })));
    if (sheets.length === 1) open(sheets[0].id);
  };

  const open = async (id) => {
    let sh;
    try { sh = await call("sheet_get", { id }); } catch (e) { reader.replaceChildren(err(e)); return; }
    reader.replaceChildren(h("article", { class: "card sheet" },
      h("div", { class: "row" }, h("h2", {}, sh.title),
        h("button", { onclick: () => save(id) }, "Als Webseite speichern (zum Drucken)")),
      sh.sections.map((s) => {
        const body = h("div", { class: "body" });
        body.innerHTML = s.body_html; // vom Kern bereits maskiert (kein Roh-HTML)
        return h("section", {}, h("h3", {}, s.heading), body,
          s.sources.length > 0 && h("p", { class: "hint" }, "Quelle: ", s.sources.join(" · ")));
      })));
    reader.scrollIntoView?.({ block: "nearest" });
  };

  const save = async (id) => {
    try {
      const path = await call("sheet_export", { id });
      if (path) toast(`Gespeichert: ${path}`);
    } catch (e) { toast(friendly(e)); }
  };

  select.addEventListener("change", loadList);
  loadList();
}

const err = (e) => errorBox(e);
