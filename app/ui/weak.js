// Liste der Schwachstellen (Heute und Fortschritt): je Eintrag „Dazu üben“ und „Lernzettel dazu“.
import { call, friendly } from "./api.js";
import { h, toast } from "./dom.js";

export function weakList(weak, nav) {
  return h("ul", { class: "weak" }, weak.map((w) => {
    const btn = h("button", { onclick: async () => {
      btn.disabled = true; btn.textContent = "Erzeuge … (dauert etwas)";
      try {
        await call("make_sheet", { subjectId: w.subject_id, kind: "item", value: w.item_id, style: "cheatsheet", length: "short" });
        toast("Kurzer Lernzettel ist fertig, du findest ihn unter „Lernzettel“.");
        btn.textContent = "Erledigt ✓";
      } catch (e) { toast(friendly(e)); btn.disabled = false; btn.textContent = "Lernzettel dazu"; }
    } }, "Lernzettel dazu");
    return h("li", { class: "card" },
      h("div", {}, h("b", {}, w.title), h("div", { class: "hint" }, `${w.subject} · ${w.failures} von ${w.reviews} Antworten verfehlt (${w.percent} %)`)),
      h("span", { class: "row" }, h("button", { class: "practice", onclick: () => nav.go("lernen", w.subject_id) }, "Dazu üben"), btn));
  }));
}
