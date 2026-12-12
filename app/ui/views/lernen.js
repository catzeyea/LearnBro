import { call, tzOffsetSecs, friendly } from "../api.js";
import { errorBox } from "../errors.js";
import { h, plural, toast } from "../dom.js";
import { panel } from "../erzeugen.js";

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
export const leave = stopKeys;

export async function render(root, nav) {
  stopKeys();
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
    list.replaceChildren(h("p", { class: "hint" }, "Lade …"));
    let cards;
    try { cards = await call("cards_list", { subjectId: select.value }); } catch (e) { list.replaceChildren(h("p", { class: "error" }, friendly(e))); return; }
    list.replaceChildren(h("p", { class: "hint" }, `${plural(cards.length, "Karte", "Karten")}, ${cards.filter((c) => c.flagged).length} als fehlerhaft gemeldet.`),
      h("ul", { class: "cardlist" }, cards.map((c) => h("li", { class: c.flagged ? "flagged" : "" },
        h("b", {}, c.front), h("div", {}, c.back),
        c.sources.length > 0 && h("div", { class: "hint" }, "Quelle: ", c.sources.join(" · ")),
        c.flagged && h("div", { class: "row" }, h("span", { class: "tag bad" }, "gemeldet"), h("span", { class: "hint" }, c.flagged),
          h("button", { onclick: async () => { try { await call("cards_restore", { cardId: c.id }); toast("Karte ist wieder dabei."); load(); } catch (e) { toast(friendly(e)); } } }, "Wieder aufnehmen"))))));
  };
  select.addEventListener("change", load);
  box.addEventListener("toggle", () => { if (box.open && !list.children.length) load(); });
  box.append(select, list);
  return box;
}

function empty(title, text, label, onclick) {
  return h("div", { class: "card empty" }, h("h2", {}, title), h("p", {}, text),
    label && h("button", { class: "primary", onclick }, label));
}

async function session(root, nav, home, subjectId) {
  const subject = home.subjects.find((s) => s.id === subjectId);
  let cards;
  try {
    cards = await call("study_queue", { subjectId, limit: 20 });
  } catch (e) {
    root.append(errorBox(e, nav));
    return;
  }
  let i = 0, shown = false, done = 0, again = 0;

  const draw = () => {
    stopKeys();
    root.replaceChildren(h("h1", {}, "Lernen"), h("p", { class: "lead" }, subject?.name ?? ""));
    if (i >= cards.length) return finish();
    const c = cards[i];
    root.append(
      h("div", { class: "row" }, h("button", { class: "link", id: "end", onclick: end, title: "Sitzung verlassen (Esc)" }, "← Beenden")),
      h("div", { id: "endbar", class: "row", role: "alert" }),
      h("div", { class: "progress-row" },
        h("progress", { max: cards.length, value: i, "aria-label": "Fortschritt" }),
        h("span", { class: "hint" }, `Karte ${i + 1} von ${cards.length}`)),
      h("section", { class: "card flash" },
        h("div", { class: "side" }, "Frage"), h("p", { class: "text" }, c.front),
        shown && [h("hr"), h("div", { class: "side" }, "Antwort"), h("p", { class: "text" }, c.back),
          c.sources.length > 0 && h("p", { class: "hint" }, "Quelle: ", c.sources.join(" · "))]),
      shown
        ? h("div", { class: "rate" }, BUTTONS.map((b) =>
            h("button", { class: b.n === 3 ? "primary" : "", onclick: () => rate(b.n), "aria-keyshortcuts": String(b.n), title: b.help },
              h("b", {}, b.label), h("small", {}, `${b.hint} · Taste ${b.n}`))))
        : h("div", { class: "rate" }, h("button", { class: "primary big", id: "reveal", onclick: reveal }, "Antwort zeigen ", h("small", {}, "(Leertaste)"))),
      h("p", { class: "hint" }, h("button", { class: "link", onclick: report, title: "Die Karte wird nicht mehr abgefragt, bis du sie unter „Alle Karten ansehen“ wieder aufnimmst." }, "Diese Karte ist fehlerhaft")));
    keyHandler = (e) => {
      if (e.target.closest?.("input,textarea")) return;
      if (e.key === "Escape") end();
      else if (!shown && (e.key === " " || e.key === "Enter")) { e.preventDefault(); reveal(); }
      else if (shown && ["1", "2", "3", "4"].includes(e.key)) rate(Number(e.key));
    };
    addEventListener("keydown", keyHandler);
    (shown ? root.querySelector(".rate .primary") : root.querySelector("#reveal"))?.focus();
  };
  const reveal = () => { shown = true; draw(); };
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
    try {
      await call("study_answer", { cardId: cards[i].id, button: n });
    } catch (e) { toast(friendly(e)); return; }
    done++; if (n === 1) again++;
    i++; shown = false; draw();
  };
  const report = () => {
    stopKeys();
    const input = h("input", { type: "text", id: "reason", placeholder: "Was stimmt nicht? (z. B. Antwort falsch)", "aria-label": "Grund" });
    const send = async () => {
      try {
        await call("study_report", { cardId: cards[i].id, reason: input.value });
      } catch (e) { toast(friendly(e)); return; }
      toast("Danke, die Karte wird nicht mehr abgefragt.");
      i++; shown = false; draw();
    };
    input.addEventListener("keydown", (e) => { if (e.key === "Enter") send(); });
    root.querySelector(".flash").after(h("div", { class: "card report" }, input,
      h("button", { class: "primary", onclick: send }, "Karte melden"), h("button", { onclick: draw }, "Abbrechen")));
    input.focus();
  };
  const finish = async () => {
    root.append(h("div", { class: "card empty" },
      h("h2", {}, done === 0 ? "Keine Karte fällig" : "Geschafft! 🎉"),
      h("p", {}, done === 0 ? "Hier ist gerade nichts zu tun." : `${plural(done, "Karte", "Karten")} gelernt, davon ${again}× „Nochmal“. Die kommen bald wieder.`),
      h("button", { class: "primary", onclick: () => nav.go("heute") }, "Zur Startseite")));
  };
  draw();
}
