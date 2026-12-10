// Vorab-Schätzung vor dem Erzeugen: Textmenge, Aufrufe, Dauer, Kosten, Hinweise.
import { call, friendly } from "./api.js";
import { h } from "./dom.js";
import { fmtElapsed } from "./progress.js";

const num = new Intl.NumberFormat("de-DE");
const money = (v, cur) => `${v.toLocaleString("de-DE", { minimumFractionDigits: 4, maximumFractionDigits: 4 })} ${cur}`;
const key = (purpose, model) => `lb.dauer.${purpose}.${model}`;

/** Dauer des letzten Laufs merken (nur auf diesem Rechner, pro Aufgabe und Modell). */
export function rememberDuration(purpose, model, seconds) {
  try { if (model) localStorage.setItem(key(purpose, model), String(Math.round(seconds))); } catch { /* ohne Speicher */ }
}
const lastDuration = (purpose, model) => {
  try { const v = localStorage.getItem(key(purpose, model)); return v ? Number(v) : null; } catch { return null; }
};

/**
 * Box „Das passiert beim Start“. `get()` liefert {subjectId, kind, value} oder null.
 * `purpose`: „task“ (Karten) oder „sheet“. `onBlocked(grund|null)` sperrt den Startknopf.
 */
export function estimateBox(purpose, get, onBlocked = () => {}) {
  const el = h("div", { class: "estimate", "aria-live": "polite" });
  let seq = 0;
  async function refresh() {
    const sel = get();
    const mine = ++seq;
    if (!sel) { el.replaceChildren(); onBlocked(null); return; }
    let e;
    try { e = await call("estimate_run", { ...sel, purpose }); } catch (err) {
      if (mine === seq) { el.replaceChildren(h("p", { class: "hint" }, `Schätzung nicht möglich: ${friendly(err)}`)); onBlocked(null); }
      return;
    }
    if (mine !== seq) return;
    const last = e.model ? lastDuration(purpose, e.model) : null;
    const size = e.chunks === 0 ? "kein lesbares Material" : e.approximate
      ? `bis zu ${e.chunks} passende Textstücke (Größe grob geschätzt, ca. ${num.format(e.chars)} Zeichen)`
      : `${num.format(e.chunks)} Textstücke, ${num.format(e.chars)} Zeichen (ca. ${num.format(e.approx_tokens)} Token)`;
    el.replaceChildren(h("h3", {}, "Das passiert beim Start"), h("ul", { class: "plain est" },
      h("li", {}, `Material: ${size}`),
      h("li", {}, `KI-Aufrufe: ${e.calls_min}–${e.calls_max} (Entwurf, Prüfung gegen die Quellen, bei Fehlern Überarbeitung)`),
      e.ready && h("li", {}, last ? `Dauer: zuletzt ${fmtElapsed(last)} mit diesem Modell` : "Dauer: noch keine Messung mit diesem Modell, rechne mit ein paar Minuten"),
      e.ready && e.local === true && h("li", {}, "Kosten: keine, die KI läuft auf deinem Rechner."),
      e.ready && e.local === false && (e.input_cost
        ? h("li", {}, `Kosten: Eingabe ca. ${money(e.input_cost[0], e.input_cost[2])} bis ${money(e.input_cost[1], e.input_cost[2])}, dazu kommt die Ausgabe (Schätzung aus deiner Preistabelle)`)
        : h("li", {}, "Kosten: kein Preis für dieses Modell hinterlegt, die Rechnung des Anbieters gilt (Preis hinterlegen: ", h("code", {}, "learnbro ai price set"), ")")),
      !e.ready && h("li", { class: "warn" }, `KI nicht bereit: ${e.problem ?? "bitte einrichten"}`)),
      e.blocker && h("p", { class: "error", role: "alert" }, `So geht es nicht: ${e.blocker}`));
    onBlocked(e.blocker ?? null);
  }
  return { el, refresh };
}
