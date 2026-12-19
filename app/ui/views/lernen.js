import { call, tzOffsetSecs, friendly } from "../api.js";
import { errorBox } from "../errors.js";
import { h, plural, toast } from "../dom.js";
import { panel } from "../erzeugen.js";
import { aiTag } from "../ai-info.js";
import { meter, skeleton } from "../components/ui.js";
import { icon } from "../icons.js";
import { addXp, confetti, countUp, lessonXp } from "../gamify.js";
import { LESSON_SIZE, recordLesson } from "../path-state.js";

const BUTTONS = [
  { n: 1, label: "Nochmal", hint: "nicht gewusst", help: "Die Karte kommt bald wieder." },
  { n: 2, label: "Schwer", hint: "mit Mühe", help: "Gewusst, aber mühsam: die Karte kommt etwas früher wieder als bei „Gut“." },
  { n: 3, label: "Gut", hint: "gewusst", help: "Gewusst: der Abstand bis zum nächsten Mal wächst." },
  { n: 4, label: "Einfach", hint: "sofort gewusst", help: "Sofort gewusst: der Abstand wächst stärker." },
];
let keyHandler = null;

function stopKeys() {
  if (keyHandler) removeEventListener("keydown", keyHandler);
  keyHandler = null;
}

/** Beim Verlassen der Ansicht (Menüwechsel) Tastenkürzel abräumen. */
export function leave() { stopKeys(); document.body.classList.remove("lesson-mode"); }

export async function render(root, nav) {
  leave();
  root.replaceChildren(h("h1", {}, "Lernen"));
  let home;
  try {
    home = await call("home", { tzOffsetSecs: tzOffsetSecs() });
  } catch (e) {
    root.append(errorBox(e, nav));
    return;
  }
  const withDue = home.subjects.filter((s) => s.due > 0);
  if (nav.subject && !nav.arg) return subjectStart(root, nav, home);
  const preset = nav.arg;
  if (preset) return session(root, nav, home, preset);
  root.append(h("p", { class: "lead" }, "Karten wiederholen: Du siehst die Frage, erinnerst dich, deckst die Antwort auf und sagst, wie gut du sie wusstest. So plant LearnBro, wann jede Karte wiederkommt. Wähle ein Fach, fällige Karten kommen zuerst."));
  if (home.subjects.length === 0) {
    root.append(empty("Noch kein Material da.", "Importiere zuerst Material, dann entstehen daraus Karten.", "Material hinzufügen", () => nav.go("material")));
    return;
  }
  if (withDue.length === 0) {
    const needCards = home.subjects.find((s) => s.chunks > 0 && s.cards === 0);
    root.append(needCards
      ? h("div", {}, empty(`„${needCards.name}“ hat noch keine Karten.`, "Lass dir aus deinem Material Lernkarten erzeugen. Jede Karte nennt ihre Quelle.", null),
          panel({ kind: "cards", subjects: home.subjects, subjectId: needCards.id, nav }))
      : empty("Heute ist nichts fällig. 🎉", "Komm morgen wieder, oder lies einen Lernzettel.", "Lernzettel öffnen", () => nav.go("lernzettel")));
    return;
  }
  root.append(goalPicker());
  root.append(h("div", { class: "picker" }, withDue.map((s) =>
    h("button", { class: "card pick", onclick: () => nav.go("lernen", s.id) },
      h("b", {}, s.name), h("span", { class: "hint" }, plural(s.due, "Karte fällig", "Karten fällig"))))));
  root.append(browser(home.subjects.filter((s) => s.cards > 0)));
  root.append(h("details", { class: "more" }, h("summary", {}, "Mehr Karten aus deinem Material erzeugen (KI)"),
    panel({ kind: "cards", subjects: home.subjects.filter((s) => s.chunks > 0), nav, onDone: () => {} })));
}

/** Karten-Tab auf der Fachseite: fällige Karten, Erzeugen, alle Karten. */
function subjectStart(root, nav, home) {
  const s = home.subjects.find((x) => x.id === nav.subject);
  if (!s) { root.append(h("p", { class: "error", role: "alert" }, "Fach nicht gefunden.")); return; }
  root.replaceChildren(h("h1", {}, "Karten"));
  if (s.due > 0) {
    root.append(h("div", { class: "card hero" }, h("div", {}, h("h2", {}, plural(s.due, "Karte fällig", "Karten fällig")), h("p", {}, "Kurz und regelmäßig schlägt lang und selten.")),
      h("button", { class: "primary big", id: "startstudy", onclick: () => nav.go("lernen", s.id) }, "Lernen starten")));
  } else if (s.cards > 0) {
    root.append(empty("Heute ist nichts fällig. 🎉", "Komm morgen wieder.", null));
  } else if (s.chunks > 0) {
    root.append(empty(`„${s.name}“ hat noch keine Karten.`, "Lass dir aus deinem Material Lernkarten erzeugen. Jede Karte nennt ihre Quelle.", null));
  } else {
    root.append(empty("Noch kein Material.", "Importiere zuerst Material, dann entstehen daraus Karten.", "Material hinzufügen", () => nav.go("material")));
    return;
  }
  root.append(browser(s.cards > 0 ? [s] : []));
  if (s.chunks > 0) root.append(h("details", { class: "more", open: s.cards === 0 }, h("summary", {}, "Karten aus deinem Material erzeugen (KI)"),
    panel({ kind: "cards", subjects: [s], subjectId: s.id, nav, onDone: () => {} })));
}

function browser(subjects) {
  if (subjects.length === 0) return null;
  const box = h("details", { class: "more" }, h("summary", {}, "Alle Karten ansehen und gemeldete wieder aufnehmen"));
  const select = h("select", { "aria-label": "Fach", hidden: subjects.length === 1 }, subjects.map((s) => h("option", { value: s.id }, s.name)));
  const list = h("div", {});
  const load = async () => {
    list.replaceChildren(skeleton(2));
    let cards;
    try { cards = await call("cards_list", { subjectId: select.value }); } catch (e) { list.replaceChildren(h("p", { class: "error" }, friendly(e))); return; }
    list.replaceChildren(h("p", { class: "hint" }, `${plural(cards.length, "Karte", "Karten")}, ${cards.filter((c) => c.flagged).length} als fehlerhaft gemeldet.`),
      h("ul", { class: "cardlist" }, cards.map((c) => h("li", { class: c.flagged ? "flagged" : "" },
        h("b", {}, c.front), h("div", {}, c.back), aiTag(c.model, c.model_kind),
        c.sources.length > 0 && h("div", { class: "hint" }, "Quelle: ", c.sources.join(" · ")),
        c.flagged && h("div", { class: "row" }, h("span", { class: "tag bad" }, "gemeldet"), h("span", { class: "hint" }, c.flagged),
          h("button", { onclick: async () => { try { await call("cards_restore", { cardId: c.id }); toast("Karte ist wieder dabei."); load(); } catch (e) { toast(friendly(e)); } } }, "Wieder aufnehmen"))))));
  };
  select.addEventListener("change", load);
  box.addEventListener("toggle", () => { if (box.open && !list.children.length) load(); });
  box.append(select, list);
  return box;
}

/** Sofortige Rückmeldung zur eben bewerteten Karte: gewusst oder nicht, mit der Lösung, wenn sie nicht saß. */
function resultStrip({ n, back }) {
  const ok = n >= 2;
  return h("div", { class: `last-result ${ok ? "ok" : "bad"}`, id: "last-result", role: "status" }, icon(ok ? "check" : "x"),
    h("div", {}, h("b", {}, n >= 4 ? "Sofort gewusst" : n === 3 ? "Gewusst" : n === 2 ? "Gewusst, aber mühsam" : "Noch nicht gewusst"),
      h("span", {}, ok ? " · die Karte kommt später wieder." : ` · richtig war: ${back} Die Karte kommt bald wieder.`)));
}

function empty(title, text, label, onclick) {
  return h("div", { class: "card empty" }, h("h2", {}, title), h("p", {}, text),
    label && h("button", { class: "primary", onclick }, label));
}

const GOALS = [["10", "10 Karten"], ["20", "20 Karten"], ["alle", "alle fälligen"]];
const SAVE_KEY = "learnbro.lernen.session";
const goalLimit = () => (sessionStorage.getItem("learnbro.lernen.goal") === "alle" ? 200 : Number(sessionStorage.getItem("learnbro.lernen.goal") || 20));

/** Auswahl des Sitzungsziels (10 / 20 / alle fälligen), gemerkt für die Sitzung. */
function goalPicker() {
  const cur = sessionStorage.getItem("learnbro.lernen.goal") || "20";
  const box = h("div", { class: "row", role: "group", "aria-label": "Sitzungsziel" }, h("span", { class: "hint" }, "Ziel pro Sitzung:"));
  for (const [v, label] of GOALS) {
    box.append(h("button", { type: "button", class: v === cur ? "primary" : "", "aria-pressed": String(v === cur), "data-goal": v, onclick: () => {
      sessionStorage.setItem("learnbro.lernen.goal", v);
      for (const b of box.querySelectorAll("button")) { const on = b.dataset.goal === v; b.className = on ? "primary" : ""; b.setAttribute("aria-pressed", String(on)); }
    } }, label));
  }
  return box;
}

const SHORTCUTS = [["Leertaste / Enter", "Prüfen (Antwort zeigen)"], ["1 2 3 4", "Nochmal, Schwer, Gut, Einfach"], ["Z", "Letzte Bewertung rückgängig machen"], ["E", "Karte bearbeiten"], ["?", "Diese Hilfe"]];

function helpDialog() {
  const d = h("dialog", { id: "keyhelp", "aria-label": "Tastaturkürzel" }, h("h2", {}, "Tastaturkürzel"),
    h("dl", { class: "keys" }, SHORTCUTS.map(([k, v]) => [h("dt", {}, h("kbd", {}, k)), h("dd", {}, v)])),
    h("button", { class: "primary", onclick: () => d.close() }, "Schließen"));
  document.body.append(d);
  d.addEventListener("close", () => d.remove());
  d.showModal?.() ?? d.setAttribute("open", "");
}

const norm = (t) => String(t).toLowerCase().replace(/[^\p{L}\p{N}]+/gu, " ").trim();

async function session(root, nav, home, subjectId) {
  const subject = home.subjects.find((s) => s.id === subjectId);
  let cards;
  try {
    cards = await call("study_queue", { subjectId, limit: goalLimit() });
  } catch (e) {
    root.append(errorBox(e, nav));
    return;
  }
  let saved = null;
  try { saved = JSON.parse(sessionStorage.getItem(SAVE_KEY)); } catch { /* egal */ }
  const resumed = saved?.subjectId === subjectId ? saved : null;
  let prev = null; // Ergebnis der gerade bewerteten Karte, wird auf der nächsten Frage kurz erklärt (#196)
  let i = 0, shown = false, done = resumed?.done ?? 0, again = resumed?.again ?? 0, lastRated = null, typed = "", typeMode = sessionStorage.getItem("learnbro.lernen.type") === "1";
  const total = () => cards.length + (resumed?.done ?? 0);
  const persist = () => sessionStorage.setItem(SAVE_KEY, JSON.stringify({ subjectId, done, again }));
  // Aktive Lernzeit: Abstände zwischen Aktionen zählen höchstens zwei Minuten, Pausen nicht.
  const startedAt = Math.floor(Date.now() / 1000);
  let lastTick = Date.now(), active = 0, timeSaved = false;
  const tick = () => { const n = Date.now(); active += Math.min(n - lastTick, 120000); lastTick = n; };
  const saveTime = async () => {
    if (timeSaved || done === 0) return;
    timeSaved = true; tick();
    try { await call("study_session_save", { subjectId, startedAt, durationSecs: Math.round(active / 1000), cards: done }); } catch { /* Statistik ist optional */ }
  };
  addEventListener("hashchange", saveTime, { once: true });

  const draw = () => {
    stopKeys();
    document.body.classList.add("lesson-mode");
    root.replaceChildren(h("h1", { class: "sr-only" }, "Lernen"));
    if (i >= cards.length) return finish();
    const c = cards[i];
    const answerBox = typeMode && !shown ? h("textarea", { id: "typed", rows: "2", "aria-label": "Deine Antwort", placeholder: "Deine Antwort (optional) …" }) : null;
    // Feedback nach dem Prüfen: grün (eingetippt und richtig), rot (eingetippt, weicht ab) oder neutral (selbst bewerten).
    const match = typed && norm(typed) === norm(c.back);
    const tone = !shown ? "" : !typed ? "info" : match ? "ok" : "bad";
    const title = tone === "ok" ? "Richtig!" : tone === "bad" ? "Nicht ganz. Vergleiche mit der Lösung" : "Lösung: wusstest du es?";
    root.append(
      h("div", { class: "lesson" },
        h("div", { class: "lesson-top" },
          h("button", { class: "icon", id: "end", onclick: end, title: "Lektion verlassen (Esc)", "aria-label": "Lektion beenden" }, icon("x")),
          meter(done, total(), "Fortschritt in der Lektion"),
          h("span", { class: "hint lesson-count" }, `Karte ${Math.min(done + 1, total())} von ${total()}`),
          h("button", { class: "link", onclick: helpDialog, "aria-keyshortcuts": "?", title: "Tastenkürzel" }, "?")),
        h("div", { id: "endbar", class: "row", role: "alert" }),
        !shown && prev && resultStrip(prev),
        h("section", { class: "card flash lesson-card" },
          h("div", { class: "side" }, "Frage"), h("p", { class: "text" }, c.front), answerBox,
          shown && typed && h("div", {}, h("div", { class: "side" }, "Deine Antwort"), h("p", { class: "text", id: "typed-out" }, typed),
            h("p", { class: match ? "ok" : "hint", id: "typed-cmp" }, match ? "✓ stimmt wörtlich überein" : "Weicht vom Kartentext ab, vergleiche selbst."))),
        h("div", { class: "row lesson-tools" },
          lastRated && h("button", { id: "undo", onclick: undo, "aria-keyshortcuts": "z" }, "↶ Rückgängig (Z)"),
          h("button", { id: "edit", onclick: edit, "aria-keyshortcuts": "e" }, "Karte bearbeiten (E)"),
          h("label", { class: "check inline" }, h("input", { type: "checkbox", id: "typemode", checked: typeMode, onchange: (e) => { typeMode = e.target.checked; sessionStorage.setItem("learnbro.lernen.type", typeMode ? "1" : "0"); draw(); } }), " Antwort selbst eintippen"),
          h("button", { class: "link", onclick: report, title: "Die Karte wird nicht mehr abgefragt, bis du sie unter „Alle Karten ansehen“ wieder aufnimmst." }, "Diese Karte ist fehlerhaft")),
        // Feste Leiste unten: erst „Prüfen“, danach Feedback mit der richtigen Lösung und der Bewertung.
        shown
          ? h("div", { class: `lesson-bar feedback ${tone}`, id: "feedback", role: "status" },
              h("div", { class: "feedback-head" }, icon(tone === "ok" ? "check" : tone === "bad" ? "x" : "info"), h("b", {}, title)),
              h("p", { class: "text solution" }, c.back),
              c.sources.length > 0 && h("p", { class: "hint" }, "Quelle: ", c.sources.join(" · "),
                h("button", { class: "link", id: "open-src", onclick: () => nav.go("material", subjectId) }, " Quelle öffnen")),
              h("div", { class: "rate" }, BUTTONS.map((b) =>
                h("button", { class: b.n === 3 ? "primary" : "", onclick: () => rate(b.n), "aria-keyshortcuts": String(b.n), title: b.help },
                  h("b", {}, b.label), h("small", {}, `${b.hint} · Taste ${b.n}`)))))
          : h("div", { class: "lesson-bar" }, h("button", { class: "primary big", id: "reveal", onclick: reveal }, "Prüfen ", h("small", {}, "(Leertaste)")))));
    keyHandler = (e) => {
      if (e.target.closest?.("input,textarea,dialog")) return;
      if (e.key === "?") { e.preventDefault(); helpDialog(); }
      else if (e.key === "Escape") end();
      else if ((e.key === "z" || e.key === "Z") && lastRated) undo();
      else if (e.key === "e" || e.key === "E") { e.preventDefault(); edit(); }
      else if (!shown && (e.key === " " || e.key === "Enter")) { e.preventDefault(); reveal(); }
      else if (shown && ["1", "2", "3", "4"].includes(e.key)) rate(Number(e.key));
    };
    addEventListener("keydown", keyHandler);
    (shown ? root.querySelector(".rate .primary") : answerBox ?? root.querySelector("#reveal"))?.focus();
  };
  const reveal = () => { typed = root.querySelector("#typed")?.value ?? ""; shown = true; draw(); };
  // Beenden: ohne bewertete Karten sofort, sonst nach kurzer Rückfrage.
  const end = () => {
    if (done === 0) { stopKeys(); nav.go("lernen"); return; }
    const bar = root.querySelector("#endbar");
    if (!bar) { nav.go("lernen"); return; }
    if (bar.children.length) { bar.replaceChildren(); return; }
    bar.replaceChildren(h("span", {}, `Sitzung beenden? ${plural(done, "Karte ist", "Karten sind")} schon bewertet und gespeichert.`),
      h("button", { class: "primary", id: "end-yes", onclick: () => { stopKeys(); nav.go("lernen"); } }, "Beenden"),
      h("button", { id: "end-no", onclick: () => bar.replaceChildren() }, "Weiterlernen"));
    bar.querySelector("#end-no").focus();
  };
  const rate = async (n) => {
    let token = null;
    try {
      token = await call("study_answer", { cardId: cards[i].id, button: n });
    } catch (e) { toast(friendly(e)); return; }
    tick();
    lastRated = { index: i, token, n };
    prev = { n, back: cards[i].back };
    done++; if (n === 1) again++;
    persist();
    i++; shown = false; typed = ""; draw();
  };
  const undo = async () => {
    if (!lastRated) return;
    try { await call("study_undo", { cardId: cards[lastRated.index].id, undo: lastRated.token ?? null }); }
    catch (e) { toast(friendly(e)); return; }
    done--; if (lastRated.n === 1) again--;
    i = lastRated.index; lastRated = null; prev = null; shown = false; typed = ""; persist();
    toast("Bewertung zurückgenommen.");
    draw();
  };
  const edit = () => {
    stopKeys();
    const c = cards[i];
    const front = h("textarea", { id: "edit-front", rows: "2", "aria-label": "Frage" }); front.value = c.front;
    const back = h("textarea", { id: "edit-back", rows: "3", "aria-label": "Antwort" }); back.value = c.back;
    const save = async () => {
      try { await call("card_edit", { cardId: c.id, front: front.value, back: back.value }); }
      catch (e) { toast(friendly(e)); return; }
      c.front = front.value.trim(); c.back = back.value.trim(); toast("Karte gespeichert."); draw();
    };
    root.querySelector(".flash").after(h("div", { class: "card report edit" }, h("div", { class: "form" }, h("label", {}, "Frage", front), h("label", {}, "Antwort", back)),
      h("div", { class: "row" }, h("button", { class: "primary", id: "edit-save", onclick: save }, "Speichern"), h("button", { onclick: draw }, "Abbrechen"))));
    front.focus();
  };
  const report = () => {
    stopKeys();
    const input = h("input", { type: "text", id: "reason", placeholder: "Was stimmt nicht? (z. B. Antwort falsch)", "aria-label": "Grund" });
    const send = async () => {
      try {
        await call("study_report", { cardId: cards[i].id, reason: input.value });
      } catch (e) { toast(friendly(e)); return; }
      toast("Danke, die Karte wird nicht mehr abgefragt.");
      lastRated = null;
      i++; shown = false; draw();
    };
    input.addEventListener("keydown", (e) => { if (e.key === "Enter") send(); });
    root.querySelector(".flash").after(h("div", { class: "card report" }, input,
      h("button", { class: "primary", onclick: send }, "Karte melden"), h("button", { onclick: draw }, "Abbrechen")));
    input.focus();
  };
  const finish = async () => {
    saveTime();
    if (done > 0) for (let n = Math.max(1, Math.floor(done / LESSON_SIZE)); n > 0; n--) recordLesson(subjectId);
    sessionStorage.removeItem(SAVE_KEY);
    let weak = [];
    try { weak = (await call("weak_topics", {})).filter((w) => w.subject_id === subjectId).slice(0, 3); } catch { /* ohne Liste */ }
    const gained = lessonXp(done, again);
    const totalXp = gained > 0 ? addXp(gained).total : null;
    const rest = (subject?.due ?? 0) - done;
    const good = Math.max(done - again, 0);
    const stat = (n, label) => h("div", { class: "stat" }, h("b", {}, n), h("span", {}, label));
    document.body.classList.remove("lesson-mode");
    const xpNum = h("b", { id: "xp-gained" }, String(gained));
    root.append(h("div", { class: "card empty lesson-done" },
      done > 0 && confetti(),
      h("h2", {}, done === 0 ? "Keine Karte fällig" : "Geschafft! 🎉"),
      h("p", {}, done === 0 ? "Hier ist gerade nichts zu tun." : "Lektion abgeschlossen. Die „Nochmal“-Karten kommen bald wieder."),
      gained > 0 && h("p", { class: "xp-gain", id: "xp-line" }, icon("star"), "+", xpNum, " XP ", h("span", { class: "hint" }, `(gesamt ${totalXp})`)),
      done > 0 && h("div", { class: "stats", id: "summary" }, stat(done, "Karten gelernt"), stat(good, "gewusst"), stat(again, "nochmal")),
      done > 0 && meter(good, done, `${good} von ${done} Karten gewusst`, "gold"),
      done > 0 && rest > 0 && h("p", { class: "hint" }, `Noch ${plural(rest, "Karte", "Karten")} fällig.`),
      weak.length > 0 && h("div", { id: "weak" }, h("p", {}, "Hier wackelt es noch:"), h("ul", { class: "plain" }, weak.map((w) => h("li", {}, `${w.title} (${w.percent} % richtig)`)))),
      h("div", { class: "row" },
        h("button", { class: "primary", id: "again", onclick: () => nav.go("lernen", subjectId) }, "Noch eine Runde"),
        h("button", { onclick: () => nav.go("heute") }, "Zurück zum Lernpfad"))));
    if (gained > 0) countUp(xpNum, gained);
  };
  draw();
}
