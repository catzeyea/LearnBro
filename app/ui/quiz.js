// Quiz pro Fach (#176): kurze Multiple-Choice-Fragen aus dem Material, jede mit Quelle, nach jeder
// Antwort sofort die Auflösung. Technisch ein Übungsblatt mit nur Multiple Choice, ohne Zeitlimit:
// es erscheint auch unter „Üben“, das Ergebnis fließt in den Verlauf und in die Schwachstellen ein.
import { call, friendly } from "./api.js";
import { errorBox } from "./errors.js";
import { h, plural } from "./dom.js";
import { kiWahl } from "./ki-wahl.js";
import { listen, progress } from "./progress.js";

const LETTERS = "abcdefghij";

/** Karte „Quiz“ für die Studio-Seite eines Fachs. */
export function quizKarte({ nav, subjectId }) {
  const host = h("section", { class: "card quiz", "aria-label": "Quiz" });
  const topic = h("input", { type: "text", id: "qz-topic", placeholder: "z. B. Subnetting (leer = ganzes Fach)", "aria-label": "Thema" });
  const count = h("select", { id: "qz-count", "aria-label": "Anzahl Fragen" }, [5, 10, 15].map((n) => h("option", { value: String(n), selected: n === 10 }, `${n} Fragen`)));
  const wahl = kiWahl({ purpose: "task", nav });
  const go = h("button", { class: "primary", id: "qz-go" }, "Quiz erstellen und starten");
  const out = h("div", { "aria-live": "polite" });
  const intro = () => host.replaceChildren(h("h2", {}, "Quiz"),
    h("p", { class: "hint" }, "Kurze Multiple-Choice-Fragen aus deinem Material. Nach jeder Antwort siehst du die Lösung mit Quelle."),
    h("div", { class: "form grid" }, h("label", { class: "field" }, h("span", { class: "lbl" }, "Thema"), topic), h("label", { class: "field" }, h("span", { class: "lbl" }, "Umfang"), count)),
    wahl.el, h("div", { class: "row" }, go), out);
  go.addEventListener("click", async () => {
    go.disabled = true;
    const p = progress({ title: "Quiz wird erstellt …", steps: [["draft", "Fragen schreiben"], ["critique", "Gegen die Quellen prüfen"], ["revise", "Überarbeiten"]], note: "Das dauert je nach KI ein paar Minuten." });
    out.replaceChildren(p.el);
    const unlisten = await listen("gen-step", (k) => p.step(k));
    try {
      const t = topic.value.trim();
      const made = await call("exam_make", { subjectId, kind: t ? "topic" : "subject", value: t, items: [], count: Number(count.value) || 10,
        types: ["mc"], difficulty: "medium", minutes: null, ai: wahl.value ?? null, title: `Quiz: ${t || "ganzes Fach"}` });
      p.stop();
      await play(made.exam_id, made.model);
    } catch (e) { p.stop(); out.replaceChildren(errorBox(e, nav)); }
    unlisten();
    go.disabled = false;
  });

  async function play(examId, model) {
    const exam = await call("exam_load", { examId });
    const began = Date.now();
    const results = []; // { task, solution, picked, points }
    let i = 0;
    const ask = () => {
      const t = exam.tasks[i];
      const box = h("div", { class: "quiz-feedback", role: "status", "aria-live": "polite" });
      const choices = h("div", { class: "choices", role: "group", "aria-label": "Antworten" });
      t.choices.forEach((c, j) => choices.append(h("button", { type: "button", class: "quiz-choice", "data-letter": LETTERS[j], onclick: () => pick(j) }, h("b", {}, `${LETTERS[j]}) `), c)));
      host.replaceChildren(h("div", { class: "row" }, h("h2", {}, exam.title), h("button", { class: "link", id: "qz-stop", onclick: () => { intro(); } }, "Beenden")),
        h("progress", { max: exam.tasks.length, value: i, "aria-label": "Fortschritt" }),
        h("p", { class: "hint" }, `Frage ${i + 1} von ${exam.tasks.length}`), h("p", { class: "text" }, t.prompt), choices, box);
      async function pick(j) {
        choices.querySelectorAll("button").forEach((b) => { b.disabled = true; });
        try {
          const s = await call("exam_solution", { questionId: t.id, answer: LETTERS[j] });
          const right = (s.auto_points ?? 0) > 0;
          results.push({ task: t, solution: s, picked: j, points: s.auto_points ?? 0, right });
          const btns = [...choices.querySelectorAll("button")];
          btns[j].classList.add(right ? "right" : "wrong");
          if (!right && s.correct_choice != null) btns[s.correct_choice]?.classList.add("right");
          box.replaceChildren(h("p", { class: right ? "ok" : "warn" }, right ? "✓ Richtig." : "✖ Leider falsch."),
            s.correct_choice != null && !right && h("p", {}, h("b", {}, "Richtig ist: "), `${LETTERS[s.correct_choice]}) ${t.choices[s.correct_choice]}`),
            h("p", {}, s.solution), s.sources?.length > 0 && h("p", { class: "hint" }, `Quelle: ${s.sources.join("; ")}`),
            h("div", { class: "row end" }, h("button", { class: "primary", id: "qz-next", onclick: () => { i++; i < exam.tasks.length ? ask() : done(); } }, i + 1 < exam.tasks.length ? "Weiter" : "Auswertung")));
          box.querySelector("#qz-next").focus();
        } catch (e) { box.replaceChildren(h("p", { class: "error", role: "alert" }, friendly(e))); }
      }
    };
    const done = async () => {
      const got = results.filter((r) => r.right).length;
      const state = h("p", { class: "hint", role: "status", "aria-live": "polite" });
      try {
        await call("exam_save_result", { examId, durationSecs: Math.round((Date.now() - began) / 1000), timedOut: false,
          answers: results.map((r) => ({ question_id: r.task.id, answer: LETTERS[r.picked], points: r.points })) });
        state.textContent = "✓ Ergebnis gespeichert (Verlauf unter „Üben“).";
      } catch (e) { state.textContent = friendly(e); }
      const wrong = results.filter((r) => !r.right);
      host.replaceChildren(h("h2", {}, `${got} von ${results.length} richtig`),
        wrong.length > 0 && h("div", {}, h("h3", {}, "Das solltest du nochmal ansehen"),
          h("ul", { class: "plain" }, wrong.map((r) => h("li", {}, h("b", {}, r.task.prompt), h("br", {}), r.solution.solution, r.solution.sources?.length > 0 && h("span", { class: "hint" }, ` (${r.solution.sources.join("; ")})`))))),
        wrong.length === 0 && h("p", { class: "ok" }, "Alles richtig."), state,
        h("div", { class: "row" },
          wrong.length > 0 && h("button", { id: "qz-cards", onclick: async (e) => {
            e.currentTarget.disabled = true;
            try { const n = await call("exam_to_cards", { questionIds: wrong.map((r) => r.task.id) }); state.textContent = `${plural(n, "Karte", "Karten")} angelegt (Fragen ohne Quelle werden übersprungen).`; }
            catch (er) { state.textContent = friendly(er); }
          } }, "Falsche Fragen zu Karten"),
          h("button", { class: "primary", id: "qz-again", onclick: () => play(examId, model) }, "Nochmal"),
          h("button", { id: "qz-new", onclick: intro }, "Neues Quiz")));
    };
    ask();
  }
  intro();
  wahl.refresh(subjectId);
  return host;
}
