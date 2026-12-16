// Arbeit (Übungsblatt) aus dem Fach erzeugen und von einer zweiten KI gegenprüfen lassen (#175).
// Gegenprüfung: die zweite KI löst jede Aufgabe selbst (ohne Musterlösung) und vergleicht.
import { call } from "./api.js";
import { errorBox } from "./errors.js";
import { h } from "./dom.js";
import { kiWahl } from "./ki-wahl.js";
import { listen, progress } from "./progress.js";

const TYPES = [["mc", "Multiple Choice"], ["free", "Freitext"], ["calc", "Rechnen"], ["case", "Fallaufgabe"]];
const VERDICT = { match: ["✓ stimmt überein", "good"], differs: ["▲ Abweichung", "warn"], unclear: ["○ unklar", "muted"] };

/** Karte „Neue Arbeit“. `onMade(exam)` wird nach dem Erzeugen (und Prüfen) aufgerufen. */
export function neueArbeit({ nav, subjectId, onMade }) {
  const topic = h("input", { type: "text", id: "na-topic", placeholder: "z. B. Subnetting (leer = ganzes Fach)", "aria-label": "Thema" });
  const count = h("input", { type: "number", id: "na-count", min: "1", max: "15", value: "10", class: "num-in" });
  const diff = h("select", { id: "na-diff" }, [["easy", "Leicht"], ["medium", "Mittel"], ["hard", "Schwer"]].map(([v, l]) => h("option", { value: v, selected: v === "medium" }, l)));
  const minutes = h("input", { type: "number", id: "na-min", min: "0", max: "600", value: "45", class: "num-in" });
  const types = h("div", { class: "row", role: "group", "aria-label": "Aufgabentypen" }, TYPES.map(([v, l]) => h("label", { class: "check" }, h("input", { type: "checkbox", value: v, checked: true }), ` ${l}`)));
  const check = h("input", { type: "checkbox", id: "na-check", checked: true });
  const checkHint = h("span", { class: "hint", id: "na-check-hint" });
  const wahl = kiWahl({ purpose: "task", nav });
  const go = h("button", { class: "primary", id: "na-go" }, "Arbeit erstellen");
  const out = h("div", { "aria-live": "polite" });
  const field = (label, c) => h("label", { class: "field" }, h("span", { class: "lbl" }, label), c);

  go.addEventListener("click", async () => {
    const chosen = [...types.querySelectorAll("input:checked")].map((i) => i.value);
    if (chosen.length === 0) { out.replaceChildren(h("p", { class: "error", role: "alert" }, "Wähle mindestens einen Aufgabentyp.")); return; }
    go.disabled = true;
    const p = progress({ title: "Arbeit wird erzeugt …", steps: [["draft", "Aufgaben schreiben"], ["critique", "Gegen die Quellen prüfen"], ["revise", "Überarbeiten"]], note: "Das dauert je nach KI ein paar Minuten." });
    out.replaceChildren(p.el);
    const unlisten = await listen("gen-step", (k) => p.step(k));
    try {
      const t = topic.value.trim();
      const made = await call("exam_make", { subjectId, kind: t ? "topic" : "subject", value: t, items: [], count: Number(count.value) || 10,
        types: chosen.length === TYPES.length ? [] : chosen, difficulty: diff.value, minutes: Number(minutes.value) || null, ai: wahl.value ?? null });
      p.stop();
      let checked = null;
      if (check.checked) checked = await runCheck(out, made.exam_id, nav, wahl.value ?? null);
      else out.replaceChildren();
      out.append(h("div", { class: "card", role: "status" }, h("p", {}, `${made.title}: ${made.questions} Aufgaben${made.time_limit_minutes ? `, ${made.time_limit_minutes} Minuten` : ""} (KI: ${made.model}).`),
        h("div", { class: "row" }, h("button", { class: "primary", id: "na-play", onclick: () => nav.go("pruefung", { subjectId, examId: made.exam_id }) }, "Jetzt durchspielen"))));
      onMade?.(made, checked);
    } catch (e) { p.stop(); out.replaceChildren(errorBox(e, nav)); }
    unlisten();
    go.disabled = false;
  });
  const el = h("section", { class: "card", "aria-label": "Neue Arbeit" }, h("h2", {}, "Neue Arbeit erstellen"),
    h("p", { class: "hint" }, "Aus deinem Material, jede Aufgabe mit Quelle. Eine zweite KI kann danach jede Aufgabe selbst lösen und mit der Musterlösung vergleichen."),
    h("div", { class: "form grid" }, field("Thema", topic), field("Anzahl Aufgaben (1–15)", count), field("Schwierigkeit", diff), field("Zeit in Minuten (0 = ohne)", minutes)),
    h("div", { class: "form" }, h("span", { class: "lbl" }, "Aufgabentypen"), types),
    wahl.el,
    h("label", { class: "check" }, check, " Von der anderen KI gegenprüfen lassen ", checkHint),
    h("div", { class: "row" }, go), out);
  wahl.refresh(subjectId);
  // Welche KI würde prüfen? Ohne zweite KI bleibt die Prüfung aus.
  call("ai_partner", { purpose: "task", ai: null }).then((w) => {
    if (w.partner) checkHint.textContent = `(${w.partner.model ?? w.partner.provider_label})`;
    else { check.checked = false; check.disabled = true; checkHint.textContent = "(keine zweite KI eingerichtet, siehe Einstellungen)"; }
  }).catch(() => {});
  return el;
}

/** Führt die Gegenprüfung aus und zeigt das Ergebnis in `host`. Gibt die Ergebnisse zurück. */
export async function runCheck(host, examId, nav, firstAi) {
  const p = progress({ title: "Die andere KI löst die Aufgaben …", note: "Sie sieht die Musterlösung nicht." });
  host.replaceChildren(p.el);
  const unlisten = await listen("crosscheck-progress", (ev) => { const [d, t] = Array.isArray(ev) ? ev : [0, 0]; if (t) p.detail?.(`Aufgabe ${Math.min(d + 1, t)} von ${t}`); });
  try {
    const who = await call("ai_partner", { purpose: "task", ai: firstAi });
    if (!who.partner) {
      p.stop();
      host.replaceChildren(h("p", { class: "hint warn", role: "status" }, "Es ist keine zweite KI eingerichtet. Richte in den Einstellungen eine lokale und eine Cloud-KI ein."));
      return null;
    }
    const r = await call("exam_crosscheck", { examId, ai: who.partner.provider_id });
    p.stop();
    host.replaceChildren(resultView(r, nav));
    return r;
  } catch (e) { p.stop(); host.replaceChildren(errorBox(e, nav)); return null; }
  finally { unlisten(); }
}

function resultView(r, nav) {
  const n = (v) => r.checks.filter((c) => c.verdict === v).length;
  const rows = r.checks.map((c, i) => {
    const [label, cls] = VERDICT[c.verdict] ?? VERDICT.unclear;
    const flagged = h("span", { class: "hint" });
    return h("li", { class: "check-row" },
      h("div", { class: "row" }, h("b", {}, `${i + 1} · ${c.prompt}`), h("span", { class: `tag ${cls}` }, label)),
      c.verdict !== "match" && h("div", { class: "cmp" }, h("div", {}, h("b", {}, "Musterlösung: "), c.reference), h("div", {}, h("b", {}, `${r.model}: `), c.other_answer)),
      c.note && h("p", { class: "hint" }, c.note),
      c.verdict === "differs" && h("div", { class: "row" },
        h("button", { onclick: async (e) => { e.currentTarget.disabled = true; try { await call("exam_flag", { questionId: c.question_id, reason: `Gegenprüfung (${r.model}): ${c.note || "Abweichung"}` }); flagged.textContent = "Als fehlerhaft gemeldet."; } catch (er) { flagged.textContent = String(er?.message ?? er); } } }, "Als fehlerhaft melden"),
        flagged));
  });
  return h("section", { class: "card crosscheck", "aria-label": "Gegenprüfung" },
    h("h3", {}, "Gegenprüfung"),
    h("p", {}, `${n("match")} von ${r.checks.length} stimmen überein, ${n("differs")} weichen ab${n("unclear") ? `, ${n("unclear")} unklar` : ""}. Geprüft von ${r.model} (${r.local ? "lokal" : "Cloud"}).`),
    h("p", { class: "hint" }, "Das ist eine Einschätzung einer zweiten KI, kein Beweis. Bei Abweichungen im Material nachsehen."),
    r.local === false && h("p", { class: "hint warn" }, "Für die Prüfung gingen Aufgaben und passende Textstellen an die Cloud-KI."),
    h("ul", { class: "plain" }, rows));
}
