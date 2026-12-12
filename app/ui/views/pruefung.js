import { call, friendly } from "../api.js";
import { errorBox } from "../errors.js";
import { fixSubject, h, plural } from "../dom.js";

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
  root.append(h("div", { class: "row" }, h("label", {}, "Fach: "), select), list);
  const load = async () => {
    let exams;
    try { exams = await call("exam_list", { subjectId: select.value }); } catch (e) { list.replaceChildren(err(e)); return; }
    if (exams.length === 0) {
      list.replaceChildren(h("div", { class: "card empty" }, h("h2", {}, "Hier gibt es noch keine Aufgaben"),
        h("p", {}, "Übungsblätter und Prüfungen erzeugst du aktuell im Terminal: „learnbro task new“ für Übungsaufgaben, „learnbro exam new“ aus einer IHK-Vorlage. Die Oberfläche dafür folgt.")));
      return;
    }
    list.replaceChildren(h("ul", { class: "sheetlist" }, exams.map((e) =>
      h("li", {}, h("button", { class: "card pick", onclick: () => start(e.id) },
        h("b", {}, e.title), h("span", { class: "hint" }, plural(e.questions, "Aufgabe", "Aufgaben"), e.stale && " · Material hat sich geändert"))))));
  };
  select.addEventListener("change", load);
  load();

  async function start(examId) {
    let exam;
    try { exam = await call("exam_load", { examId }); } catch (e) { list.replaceChildren(err(e)); return; }
    const answers = exam.tasks.map(() => "");
    let i = 0;
    let deadline = exam.time_limit_minutes ? Date.now() + exam.time_limit_minutes * 60000 : null;
    const began = Date.now();
    const clock = h("span", { class: "clock", role: "timer" });
    const tick = () => {
      if (!deadline) return;
      const left = Math.max(0, Math.round((deadline - Date.now()) / 1000));
      clock.textContent = `Noch ${Math.floor(left / 60)}:${String(left % 60).padStart(2, "0")} min`;
      clock.classList.toggle("late", left < 300);
      if (left === 0) { stopTimer(); finish(true); }
    };

    const intro = () => {
      root.replaceChildren(h("h1", {}, exam.title),
        h("div", { class: "card" },
          h("p", {}, `${plural(exam.tasks.length, "Aufgabe", "Aufgaben")}, ${exam.total_points} Punkte, Zeit: ${exam.time_limit_minutes ? exam.time_limit_minutes + " Minuten" : "unbegrenzt"}.`),
          h("p", { class: "hint" }, "Bei Multiple Choice klickst du die Antwort an, sonst schreibst du in das Feld. Leer lassen geht. Nach Ablauf der Zeit endet die Prüfung. Das Ergebnis wird nicht gespeichert."),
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
      const cancelBar = h("div", { class: "row", id: "cancelbar", role: "alert" });
      const cancel = () => {
        cancelBar.replaceChildren(h("span", {}, "Prüfung wirklich abbrechen? Deine Antworten gehen verloren."),
          h("button", { class: "primary", id: "cancel-yes", onclick: () => { stopTimer(); render(root, nav); } }, "Ja, abbrechen"),
          h("button", { id: "cancel-no", onclick: () => cancelBar.replaceChildren() }, "Weiter üben"));
        cancelBar.querySelector("#cancel-no").focus();
      };
      root.replaceChildren(h("div", { class: "row" }, h("h1", {}, exam.title), clock, h("button", { class: "link", id: "cancel", onclick: cancel }, "Abbrechen")), cancelBar,
        h("progress", { max: exam.tasks.length, value: i, "aria-label": "Fortschritt" }),
        h("section", { class: "card" },
          h("p", { class: "hint" }, `Aufgabe ${i + 1} von ${exam.tasks.length} · ${t.points} Punkte`),
          h("p", { class: "text" }, t.prompt), field),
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
            s.auto_points !== null ? h("p", { class: "hint" }, `→ ${s.auto_points} von ${s.max_points} Punkten (automatisch)`) : rate);
        }),
        h("div", { class: "row end" }, h("button", { class: "primary", onclick: () => render(root, nav) }, "Zurück zur Übersicht")));
      await sum();
    };
    intro();
  }
}

const err = (e) => errorBox(e);
