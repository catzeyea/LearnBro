import { call, friendly } from "../api.js";
import { fixSubject, h, toast } from "../dom.js";
import { panel } from "../erzeugen.js";
import { errorBox } from "../errors.js";
import { aiTag } from "../ai-info.js";
import { kiWahl } from "../ki-wahl.js";
import { listen, progress } from "../progress.js";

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
    const secs = sh.sections.map((s, i) => {
      const body = h("div", { class: "body" });
      body.innerHTML = s.body_html; // vom Kern bereits maskiert (kein Roh-HTML)
      const el = h("details", { class: "sec", open: "", id: `sec-${i + 1}` },
        h("summary", {}, h("span", { class: "num", "aria-hidden": "true" }, String(i + 1)), h("h3", {}, s.heading)),
        body,
        s.sources.length > 0 && h("p", { class: "srcs" }, h("span", { class: "hint" }, "Quelle: "), s.sources.map((q) => h("span", { class: "src" }, q))));
      return { el, heading: s.heading, words: (body.textContent || "").trim().split(/\s+/).filter(Boolean).length };
    });
    const minutes = Math.max(1, Math.round(secs.reduce((n, x) => n + x.words, 0) / 200));
    const toggleAll = (open) => secs.forEach((x) => { x.el.open = open; });
    reader.replaceChildren(h("article", { class: "card sheet artifact" },
      h("header", { class: "sheet-head" },
        h("p", { class: "eyebrow" }, "Lernzettel"),
        h("div", { class: "row" }, h("h2", {}, sh.title), aiTag(sh.model, sh.model_kind)),
        h("p", { class: "hint meta" }, `${secs.length} ${secs.length === 1 ? "Abschnitt" : "Abschnitte"} · etwa ${minutes} Min. Lesezeit`),
        h("div", { class: "row" },
          h("button", { onclick: () => save(id) }, "Als Webseite speichern (zum Drucken)"),
          h("button", { class: "regen-btn", onclick: () => regenerate(id, sh) }, "Mit anderer KI neu erzeugen"),
          h("button", { class: "review-btn", onclick: (e) => review(id, e.currentTarget) }, "Von anderer KI prüfen lassen"))),
      h("div", { class: "regen" }),
      h("div", { class: "review", "aria-live": "polite" }),
      secs.length > 1 && h("nav", { class: "toc", "aria-label": "Inhalt" },
        h("div", { class: "row" }, h("b", {}, "Auf einen Blick"),
          h("span", { class: "row" }, h("button", { class: "link", id: "sec-open", onclick: () => toggleAll(true) }, "Alle aufklappen"), h("button", { class: "link", id: "sec-close", onclick: () => toggleAll(false) }, "Alle zuklappen"))),
        h("ol", {}, secs.map((x, i) => h("li", {}, h("button", { class: "link", onclick: () => { x.el.open = true; x.el.scrollIntoView?.({ block: "start", behavior: "smooth" }); } }, x.heading))))),
      secs.map((x) => x.el)));
    reader.scrollIntoView?.({ block: "nearest" });
  };

  // Zweite Meinung (#137): die andere KI (lokal ↔ Cloud) prüft den Lernzettel gegen seine Quellen, ändert nichts.
  const review = async (id, btn) => {
    const box = reader.querySelector(".review");
    btn.disabled = true;
    const p = progress({ title: "Die andere KI prüft den Lernzettel …" });
    box.replaceChildren(p.el);
    try {
      const who = await call("ai_partner", { purpose: "sheet", ai: null });
      if (!who.partner) {
        p.stop();
        box.replaceChildren(h("p", { class: "hint warn", role: "status" }, "Es ist keine andere KI eingerichtet (lokal oder Cloud). Richte sie in den Einstellungen ein."));
      } else {
        const r = await call("sheet_review", { id, ai: who.partner.provider_id });
        p.stop();
        box.replaceChildren(h("section", { class: "card", role: "status" }, h("h3", {}, `Prüfung durch ${r.model}`),
          r.problems.length === 0
            ? h("p", {}, "Die andere KI hat nichts gefunden, das nicht durch die Quellen gedeckt ist. Das ist keine Garantie.")
            : [h("p", {}, "Die andere KI meldet:"), h("ul", {}, r.problems.map((x) => h("li", {}, x))),
               h("p", { class: "hint" }, "Am Lernzettel wurde nichts geändert. Prüfe die Stellen an der Quelle oder erzeuge ihn mit der anderen KI neu.")]));
      }
    } catch (e) { p.stop(); box.replaceChildren(errorBox(e, nav)); }
    btn.disabled = false;
  };

  // Neu erzeugen mit einer anderen KI (#142): derselbe Stoff, der alte Lernzettel bleibt bis zur Bestätigung.
  const regenerate = (id, sh) => {
    const box = reader.querySelector(".regen");
    if (box.children.length) { box.replaceChildren(); return; }
    const wahl = kiWahl({ purpose: "sheet", nav });
    const go = h("button", { class: "primary regen-go" }, "Neu erzeugen");
    const out = h("div", { "aria-live": "polite" });
    go.addEventListener("click", async () => {
      go.disabled = true;
      const p = progress({ title: "Lernzettel wird neu erzeugt …", steps: [["draft", "Entwurf schreiben"], ["critique", "Gegen die Quellen prüfen"], ["revise", "Überarbeiten"]] });
      out.replaceChildren(p.el);
      const unlisten = await listen("gen-step", (k) => p.step(k));
      try {
        const made = await call("sheet_regenerate", { id, ai: wahl.value ?? null });
        p.stop();
        out.replaceChildren(h("div", { class: "card", role: "status" },
          h("p", {}, `Neuer Lernzettel von ${made.model} ist fertig. Der alte (${sh.model ?? "KI unbekannt"}) ist noch da.`),
          h("div", { class: "row" },
            h("button", { class: "primary", onclick: () => open(made.ids[0]) }, "Neuen ansehen"),
            h("button", { class: "discard-old", onclick: async () => { try { await call("sheet_discard", { id }); toast("Alter Lernzettel gelöscht."); await loadList(); open(made.ids[0]); } catch (e) { toast(friendly(e)); } } }, "Alten löschen"),
            h("button", { class: "keep-both", onclick: async () => { await loadList(); open(made.ids[0]); } }, "Beide behalten"))));
      } catch (e) { p.stop(); out.replaceChildren(errorBox(e, nav)); }
      unlisten();
      go.disabled = false;
    });
    box.replaceChildren(h("section", { class: "card" }, h("h3", {}, "Mit anderer KI neu erzeugen"),
      h("p", { class: "hint" }, "Wähle die andere KI. Der neue Lernzettel entsteht aus denselben Quellen; der alte bleibt, bis du ihn löschst."),
      wahl.el, h("div", { class: "row" }, go), out));
    wahl.refresh(select.value);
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
