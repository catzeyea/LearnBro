// Ergebnisansicht nach dem Erzeugen: prüfen, verwerfen, rückgängig machen, weiter.
import { call, friendly } from "./api.js";
import { h, plural, toast } from "./dom.js";
import { fmtElapsed } from "./progress.js";

const num = new Intl.NumberFormat("de-DE");
const money = (v, cur) => `${v.toLocaleString("de-DE", { minimumFractionDigits: 4, maximumFractionDigits: 4 })} ${cur}`;

function usageLine(made, took) {
  const u = made.usage;
  const parts = [`KI: ${made.model} (${u.cloud ? "Cloud" : "lokal"})`, `Dauer ${fmtElapsed(took)}`];
  if (u.calls > 0) parts.push(plural(u.calls, "Aufruf", "Aufrufe"));
  if (u.input_tokens + u.output_tokens > 0) parts.push(`${num.format(u.input_tokens)} Token ein, ${num.format(u.output_tokens)} aus`);
  if (!u.cloud) parts.push("keine Kosten");
  else if (u.cost) parts.push(`Kosten ca. ${money(u.cost[0], u.cost[1])} (Schätzung aus deiner Preistabelle${u.unpriced ? ", für einzelne Aufrufe fehlt ein Preis" : ""})`);
  else parts.push("Kosten: kein Preis hinterlegt, es gilt die Rechnung des Anbieters");
  return h("p", { class: "hint" }, parts.join(" · "));
}

/** `kind`: „cards“ oder „sheet“. `onChange` nach Verwerfen (z. B. Liste neu laden). */
export function resultView({ kind, made, took, subjectId, nav }) {
  const cards = kind === "cards";
  const box = h("div", { class: "result-view" });
  const dups = made.dropped.filter((d) => /Duplikat/i.test(d)).length;
  const others = made.dropped.filter((d) => !/Duplikat/i.test(d));

  const head = h("p", { class: "ok" }, cards
    ? `✓ ${plural(made.count, "Karte", "Karten")} erzeugt, jede mit Quelle.`
    : `✓ Lernzettel mit ${plural(made.count, "Abschnitt", "Abschnitten")} erzeugt.`);
  const notes = [
    usageLine(made, took),
    made.fixed > 0 && h("p", { class: "hint" }, `${plural(made.fixed, "Fehler wurde", "Fehler wurden")} beim Prüfen gefunden und korrigiert.`),
    dups > 0 && h("p", { class: "hint" }, `${plural(dups, "Karte war", "Karten waren")} einer vorhandenen zu ähnlich und wurde nicht angelegt.`),
    others.length > 0 && h("details", {}, h("summary", {}, `Verworfen (${others.length})`), h("ul", {}, others.map((d) => h("li", {}, d))))];

  const status = h("p", { class: "hint", "aria-live": "polite" });
  const actions = h("div", { class: "row" });
  const body = h("div", {});

  if (cards) {
    let remaining = [...made.ids];
    const list = h("ul", { class: "cardlist newcards" });
    const undo = h("div", { class: "row" });
    const draw = () => {
      undo.replaceChildren(remaining.length > 0 && h("button", { class: "link", onclick: askUndo }, `Alle ${remaining.length} neuen Karten rückgängig machen`));
      learn.disabled = remaining.length === 0;
    };
    const askUndo = () => {
      undo.replaceChildren(h("span", {}, `Wirklich alle ${remaining.length} neuen Karten entfernen? `),
        h("button", { class: "danger", onclick: async () => {
          try {
            const n = await call("cards_discard", { ids: remaining });
            remaining = []; list.replaceChildren(); status.textContent = `${plural(n, "Karte", "Karten")} entfernt.`; draw();
          } catch (e) { toast(friendly(e)); }
        } }, "Ja, entfernen"), h("button", { onclick: draw }, "Abbrechen"));
    };
    const learn = h("button", { class: "primary", onclick: () => nav?.go("lernen", subjectId) }, "Jetzt lernen");
    actions.append(learn);
    body.append(h("details", { open: true }, h("summary", {}, "Neue Karten prüfen"),
      h("p", { class: "hint" }, "Karte passt nicht? Verwerfen entfernt sie sofort. Später beim Lernen kannst du Karten auch als fehlerhaft melden."), list), undo);
    call("cards_by_ids", { ids: made.ids }).then((rows) => {
      list.replaceChildren(...rows.map((c) => {
        const li = h("li", {}, h("b", {}, c.front), h("div", { class: "text" }, c.back),
          h("div", { class: "hint" }, c.sources.length ? `Quelle: ${c.sources.join(" · ")}` : "Quelle fehlt"),
          h("button", { class: "link", onclick: async () => {
            try {
              await call("cards_discard", { ids: [c.id] });
              remaining = remaining.filter((x) => x !== c.id); li.remove(); status.textContent = "Karte verworfen."; draw();
            } catch (e) { toast(friendly(e)); }
          } }, "Verwerfen"));
        return li;
      }));
      draw();
    }).catch((e) => list.replaceChildren(h("li", { class: "error" }, friendly(e))));
    draw();
  } else {
    const undo = h("div", { class: "row" });
    const open = h("button", { class: "primary", onclick: () => nav?.go("lernzettel", subjectId) }, "Lernzettel ansehen");
    const askUndo = () => undo.replaceChildren(h("span", {}, "Diesen Lernzettel wirklich entfernen? "),
      h("button", { class: "danger", onclick: async () => {
        try { await call("sheet_discard", { id: made.ids[0] }); status.textContent = "Lernzettel entfernt."; undo.replaceChildren(); open.disabled = true; }
        catch (e) { toast(friendly(e)); }
      } }, "Ja, entfernen"), h("button", { onclick: () => undo.replaceChildren(h("button", { class: "link", onclick: askUndo }, "Lernzettel rückgängig machen")) }, "Abbrechen"));
    undo.append(h("button", { class: "link", onclick: askUndo }, "Lernzettel rückgängig machen"));
    actions.append(open); body.append(undo);
  }
  box.append(head, ...notes, status, body, actions);
  return box;
}
