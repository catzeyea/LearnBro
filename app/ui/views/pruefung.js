import { call, friendly } from "../api.js";
import { errorBox } from "../errors.js";
import { fixSubject, h, plural } from "../dom.js";
import { neueArbeit, runCheck } from "../arbeit-neu.js";

let timer = null;
const stopTimer = () => { clearInterval(timer); timer = null; };
/** Beim Verlassen der Ansicht die Uhr anhalten. */
export const leave = stopTimer;

export async function render(root, nav) {
  stopTimer();
  root.replaceChildren(h("h1", {}, "Prüfung üben"),
    h("p", { class: "lead" }, "Spiele eine Prüfung oder ein Übungsblatt wie im Ernstfall durch, mit Zeitlimit wenn vorgegeben. Am Ende siehst du Musterlösungen, Quellen und eine Note."));
  let subjects;
  try { subjects = await call("list_subjects"); } catch (e) { root.append(err(e)); return; }
  if (subjects.length === 0) {
    root.append(h("div", { class: "card empty" }, h("h2", {}, "Noch kein Fach"), h("p", {}, "Importiere zuerst Material."),
      h("button", { class: "primary", onclick: () => nav.go("material") }, "Material hinzufügen")));
    return;
  }
  const select = h("select", { "aria-label": "Fach" }, subjects.map((s) => h("option", { value: s.id }, s.name)));
  fixSubject(nav, select);
  const list = h("div", {});
  const history = h("div", { id: "history" });
  root.append(h("div", { class: "row" }, h("label", {}, "Fach: "), select), list, history);
  const loadHistory = async () => {
    let rows = [];
    try { rows = await call("exam_history", { subjectId: select.value }); } catch { rows = []; }
    history.replaceChildren(rows.length > 0 && h("section", { class: "card" }, h("h2", {}, "Bisherige Versuche"),
      h("table", {}, h("thead", {}, h("tr", {}, ["Datum", "Prüfung", "Punkte", "Note", "Zeit"].map((t) => h("th", { scope: "col" }, t)))),
        h("tbody", {}, rows.map((r) => h("tr", {}, h("td", {}, new Date(r.finished_at * 1000).toLocaleDateString("de-DE")), h("td", {}, r.exam_title),
          h("td", { class: "num" }, `${r.got} / ${r.total}`), h("td", {}, String(r.grade)), h("td", {}, `${Math.round(r.duration_secs / 60)} min${r.timed_out ? " (Zeit abgelaufen)" : ""}`)))))));
  };
  const load = async () => {
    let exams;
    try { exams = await call("exam_list", { subjectId: select.value }); } catch (e) { list.replaceChildren(err(e)); return; }
    const fresh = neueArbeit({ nav, subjectId: select.value, onMade: () => { /* Liste bleibt, bis man sie neu öffnet */ } });
    if (exams.length === 0) {
      list.replaceChildren(fresh, h("p", { class: "hint" }, "Noch keine Arbeiten in diesem Fach. Erstelle oben die erste. Aus einer IHK-Vorlage entsteht eine Prüfung weiterhin im Terminal mit „learnbro exam new“."));
      return;
    }
    list.replaceChildren(fresh, h("ul", { class: "sheetlist" }, exams.map((e) => {
      const slot = h("div", { class: "check-slot" });
      return h("li", {}, h("button", { class: "card pick", onclick: () => start(e.id) },
        h("b", {}, e.title), h("span", { class: "hint" }, plural(e.questions, "Aufgabe", "Aufgaben"), e.stale && " · Material hat sich geändert")),
        h("div", { class: "row" }, h("button", { class: "check-btn", onclick: (ev) => { ev.currentTarget.disabled = true; runCheck(slot, e.id, nav, null).finally(() => { ev.currentTarget.disabled = false; }); } }, "Von der anderen KI gegenprüfen")),
        slot);
    })));
  };
  // Sprung aus „Arbeiten“ (Probearbeit durchspielen): Fach wählen und die Prüfung gleich starten.
  const jump = nav.arg && typeof nav.arg === "object" ? nav.arg : null;
  if (jump?.subjectId && subjects.some((s) => s.id === jump.subjectId)) select.value = jump.subjectId;
  select.addEventListener("change", () => { load(); loadHistory(); });
  load(); loadHistory();
  if (jump?.examId) start(jump.examId);

  async function start(examId) {
    let exam;
    try { exam = await call("exam_load", { examId }); } catch (e) { list.replaceChildren(err(e)); return; }
    const answers = exam.tasks.map(() => "");
    const marked = new Set();
    let i = 0, paused = false, pausedAt = 0, warned = 0;
    let deadline = exam.time_limit_minutes ? Date.now() + exam.time_limit_minutes * 60000 : null;
    const began = Date.now();
    const clock = h("span", { class: "clock", role: "timer" });
    const warn = h("p", { class: "hint warn", role: "alert", id: "timewarn" });
    const togglePause = () => {
      if (!exam.time_limit_minutes) { paused = !paused; question(); return; }
      if (!paused) { paused = true; pausedAt = Date.now(); } else { deadline += Date.now() - pausedAt; paused = false; }
      question();
    };
    const cancelAsk = () => {
      const bar = root.querySelector("#cancelbar");
      bar.replaceChildren(h("span", {}, "Prüfung wirklich abbrechen? Deine Antworten gehen verloren."),
        h("button", { class: "primary", id: "cancel-yes", onclick: () => { stopTimer(); render(root, nav); } }, "Ja, abbrechen"),
        h("button", { id: "cancel-no", onclick: () => bar.replaceChildren() }, "Weiter üben"));
      bar.querySelector("#cancel-no").focus();
    };
    const tick = () => {
      if (!deadline || paused) return;
      const left = Math.max(0, Math.round((deadline - Date.now()) / 1000));
      clock.textContent = `Noch ${Math.floor(left / 60)}:${String(left % 60).padStart(2, "0")} min`;
      clock.classList.toggle("late", left < 300);
      const level = left <= 60 ? 2 : left <= 300 ? 1 : 0;
      if (level > warned && left > 0) { warned = level; warn.textContent = level === 2 ? "Noch eine Minute." : "Noch fünf Minuten."; }
      if (left === 0) { stopTimer(); finish(true); }
    };

    const intro = () => {
      root.replaceChildren(h("h1", {}, exam.title),
        h("div", { class: "card" },
          h("p", {}, `${plural(exam.tasks.length, "Aufgabe", "Aufgaben")}, ${exam.total_points} Punkte, Zeit: ${exam.time_limit_minutes ? exam.time_limit_minutes + " Minuten" : "unbegrenzt"}.`),
          h("p", { class: "hint" }, "Bei Multiple Choice klickst du die Antwort an, sonst schreibst du in das Feld. Leer lassen geht. Nach Ablauf der Zeit endet die Prüfung. Du kannst die Prüfung pausieren oder abbrechen. Das Ergebnis speicherst du am Ende, es erscheint im Verlauf und fließt in die Schwachstellen ein."),
          h("div", { class: "row end" }, h("button", { onclick: () => render(root, nav) }, "Zurück zur Liste"), h("button", { class: "primary big", onclick: begin }, "Prüfung starten"))));
    };
    const begin = () => { deadline = exam.time_limit_minutes ? Date.now() + exam.time_limit_minutes * 60000 : null; timer = setInterval(tick, 1000); question(); tick(); };

    const question = () => {
      const t = exam.tasks[i];
      let field;
      if (t.kind === "mc") {
        field = h("div", { class: "choices", role: "radiogroup", "aria-label": "Antwort" }, t.choices.map((c, j) =>
          h("label", { class: "choice" }, h("input", { type: "radio", name: "mc", value: "abcdefghij"[j], checked: answers[i] === "abcdefghij"[j], onchange: () => { answers[i] = "abcdefghij"[j]; } }),
            ` ${"abcdefghij"[j]}) ${c}`)));
      } else {
        field = h("textarea", { rows: "6", "aria-label": "Deine Antwort", placeholder: "Deine Antwort …" });
        field.value = answers[i];
        field.addEventListener("input", () => { answers[i] = field.value; });
      }
      const overview = h("nav", { class: "taskmap", "aria-label": "Aufgabenübersicht" }, exam.tasks.map((_, k) =>
        h("button", { type: "button", class: `${k === i ? "primary" : ""}${marked.has(k) ? " marked" : ""}`, "aria-current": k === i ? "step" : null,
          "aria-label": `Aufgabe ${k + 1}${answers[k] ? ", beantwortet" : ", offen"}${marked.has(k) ? ", markiert" : ""}`, onclick: () => { i = k; question(); } },
          `${k + 1}${marked.has(k) ? "⚑" : answers[k] ? "✓" : ""}`)));
      root.replaceChildren(h("div", { class: "row" }, h("h1", {}, exam.title), clock,
          h("button", { id: "pause", onclick: togglePause }, paused ? "Weiter" : "Pause"),
          h("button", { class: "link", id: "cancel", onclick: cancelAsk }, "Abbrechen")),
        h("div", { id: "cancelbar", class: "row", role: "alert" }), warn,
        h("progress", { max: exam.tasks.length, value: i, "aria-label": "Fortschritt" }), overview,
        paused ? h("section", { class: "card empty", id: "pausecard" }, h("h2", {}, "Pause"), h("p", {}, exam.time_limit_minutes ? "Die Zeit steht. Die Aufgaben sind verborgen." : "Kein Zeitlimit, nimm dir Zeit."), h("button", { class: "primary", onclick: togglePause }, "Weitermachen")) :
        h("section", { class: "card" },
          h("p", { class: "hint" }, `Aufgabe ${i + 1} von ${exam.tasks.length} · ${t.points} Punkte`),
          h("p", { class: "text" }, t.prompt), field,
          h("label", { class: "check" }, h("input", { type: "checkbox", id: "mark", checked: marked.has(i), onchange: (e) => { e.target.checked ? marked.add(i) : marked.delete(i); question(); } }), " Zum Wiederkommen markieren")),
        h("div", { class: "row end" },
          i > 0 && h("button", { onclick: () => { i--; question(); tick(); } }, "Zurück"),
          i < exam.tasks.length - 1
            ? h("button", { class: "primary", onclick: () => { i++; question(); tick(); } }, "Weiter")
            : h("button", { class: "primary", onclick: () => finish(false) }, "Prüfung abgeben und auswerten")));
      tick();
    };

    const finish = async (timeUp) => {
      stopTimer();
      const used = Math.round((Date.now() - began) / 60000);
      const solutions = [];
      try {
        for (let k = 0; k < exam.tasks.length; k++) solutions.push(await call("exam_solution", { questionId: exam.tasks[k].id, answer: answers[k] }));
      } catch (e) { root.replaceChildren(err(e)); return; }
      const self = solutions.map((s) => s.auto_points);
      const total = h("div", { class: "card total", "aria-live": "polite" });
      const sum = async () => {
        const got = self.reduce((n, p) => n + (p ?? 0), 0);
        const open = self.filter((p) => p === null).length;
        const g = await call("exam_grade", { got, total: exam.total_points });
        total.replaceChildren(h("h2", {}, `${got} von ${exam.total_points} Punkten (${Math.round(g.percent)} %) · Note ${g.grade}`),
          open > 0 && h("p", { class: "hint" }, `${plural(open, "Aufgabe", "Aufgaben")} noch ohne eigene Bewertung. Bewerte dich ehrlich: Das hilft nur dir.`),
          h("p", { class: "hint" }, `Zeit: ${used} min${timeUp ? " (Zeit abgelaufen)" : ""}. Üblicher IHK-Notenschlüssel, einzelne Prüfungen können abweichen.`));
      };
      const saveState = h("span", { class: "hint", id: "savestate", role: "status", "aria-live": "polite" }, "Noch nicht gespeichert.");
      let saved = false;
      const save = async () => {
        if (saved) return;
        try {
          await call("exam_save_result", { examId, durationSecs: Math.round((Date.now() - began) / 1000), timedOut: !!timeUp,
            answers: exam.tasks.map((t, k) => ({ question_id: t.id, answer: answers[k] ?? "", points: self[k] ?? 0 })) });
          saved = true; saveState.textContent = "✓ Gespeichert. Der Versuch steht im Verlauf.";
          root.querySelector("#save").disabled = true;
        } catch (e) { saveState.textContent = friendly(e); }
      };
      const wrong = () => exam.tasks.filter((t, k) => (self[k] ?? 0) * 2 < solutions[k].max_points).map((t) => t.id);
      const toCards = async () => {
        const ids = wrong();
        if (ids.length === 0) { saveState.textContent = "Keine falschen Aufgaben."; return; }
        try { const n = await call("exam_to_cards", { questionIds: ids }); saveState.textContent = `${plural(n, "Karte", "Karten")} angelegt (Aufgaben ohne Quelle werden übersprungen).`; }
        catch (e) { saveState.textContent = friendly(e); }
      };
      const flagButton = (qid) => {
        const b = h("button", { class: "link", onclick: async () => {
          try { await call("exam_flag", { questionId: qid, reason: "In der Prüfung als fehlerhaft gemeldet" }); b.textContent = "Gemeldet, wird nicht mehr abgefragt"; b.disabled = true; }
          catch (e) { b.textContent = friendly(e); }
        } }, "Diese Aufgabe ist fehlerhaft");
        return b;
      };
      root.replaceChildren(h("h1", {}, "Auswertung"), total,
        ...exam.tasks.map((t, k) => {
          const s = solutions[k];
          const mine = answers[k]?.trim();
          const rate = s.auto_points === null && h("div", { class: "row" }, h("span", {}, "Wie viele Punkte gibst du dir? "),
            [0, 0.5, 1].map((f) => h("button", { onclick: async (e) => {
              self[k] = Math.round(s.max_points * f * 2) / 2;
              e.target.parentElement.querySelectorAll("button").forEach((b) => b.classList.remove("primary")); e.target.classList.add("primary");
              await sum();
            } }, f === 0 ? "falsch (0)" : f === 1 ? `richtig (${s.max_points})` : `teilweise (${s.max_points / 2})`)));
          return h("section", { class: "card result-q" },
            h("p", { class: "hint" }, `Aufgabe ${k + 1} · ${s.max_points} Punkte`), h("p", { class: "text" }, t.prompt),
            t.kind === "mc"
              ? h("ul", { class: "plain" }, t.choices.map((c, j) => h("li", { class: j === s.correct_choice ? "right" : (answers[k] === "abcdefghij"[j] ? "wrong" : "") },
                  `${"abcdefghij"[j]}) ${c}`, j === s.correct_choice && " ✓", answers[k] === "abcdefghij"[j] && " ← deine Antwort")))
              : h("p", {}, h("b", {}, "Deine Antwort: "), mine || "(keine)"),
            h("p", {}, h("b", {}, "Musterlösung: "), s.solution), s.note && h("p", { class: "hint" }, s.note),
            s.sources.length > 0 && h("p", { class: "hint" }, "Quelle: ", s.sources.join(" · ")),
            s.auto_points !== null ? h("p", { class: "hint" }, `→ ${s.auto_points} von ${s.max_points} Punkten (automatisch)`) : rate,
            h("div", { class: "row" }, flagButton(t.id)));
        }),
        h("div", { class: "row end", id: "endrow" }, saveState,
          h("button", { id: "tocards", onclick: toCards }, "Falsche Aufgaben zu Karten machen"),
          h("button", { class: "primary", id: "save", onclick: save }, "Ergebnis speichern"),
          h("button", { onclick: () => render(root, nav) }, "Zur Übersicht")));
      await sum();
    };
    intro();
  }
}

const err = (e) => errorBox(e);
