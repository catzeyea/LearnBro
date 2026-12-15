import { call, tzOffsetSecs, friendly } from "../api.js";
import { errorBox } from "../errors.js";
import { h, plural, toast } from "../dom.js";
import { startTour } from "../tour.js";
import { statsCard } from "../stats.js";

const HIDE_KEY = "lb.start.aus";
const startHidden = () => localStorage.getItem(HIDE_KEY) === "1";

const GOALS = { make_cards: "Karten erzeugen", import: "Material importieren" };

export async function render(root, nav) {
  root.replaceChildren(h("h1", {}, "Heute"), h("p", { class: "lead" }, "Dein nächster Schritt auf einen Blick: was heute fällig ist, wo es noch hakt und was du als Nächstes tun kannst."));
  let home;
  try {
    home = await call("home", { tzOffsetSecs: tzOffsetSecs() });
  } catch (e) {
    root.append(errorBox(e, nav));
    return;
  }
  nav.setBadge("lernen", home.subjects.reduce((n, s) => n + s.due, 0));
  const ai = await call("ai_status").catch(() => null);
  const weak = await call("weak_topics", { limit: 5 }).catch(() => []);
  const next = await call("assessment_next", { tzOffsetSecs: tzOffsetSecs() }).catch(() => null);
  root.append(hero(home, nav), nextAssessment(next, nav), goalBar(home), stats(home));
  const noMaterial = home.subjects.length === 0 || home.subjects.every((s) => s.chunks === 0);
  const todo = !(ai?.ready && home.subjects.some((s) => s.chunks > 0) && home.subjects.some((s) => s.cards > 0) && home.today > 0);
  if (noMaterial) {
    root.append(h("h2", {}, "So startest du"), steps(home, nav, ai));
  } else {
    if (todo && !startHidden()) root.append(startCard(home, nav, ai, () => render(root, nav)));
    else if (ai && !ai.ready) root.append(aiHint(nav));
    if (weak.length > 0) root.append(h("h2", {}, "Hier hakt es noch"), weakList(weak));
    root.append(h("h2", {}, "Deine Fächer"), subjectTable(home, nav));
    root.append(await statsCard());
  }
}

function startCard(home, nav, ai, redraw) {
  return h("section", { class: "card", "aria-label": "Erste Schritte" },
    h("div", { class: "row" }, h("h2", {}, "Erste Schritte"),
      h("span", { class: "row" },
        h("button", { class: "link", onclick: () => startTour(nav) }, "Rundgang starten"),
        h("button", { class: "link", title: "Du findest die Anleitung weiter unter „Hilfe“.", onclick: () => { localStorage.setItem(HIDE_KEY, "1"); redraw(); } }, "Ausblenden"))),
    steps(home, nav, ai));
}

function hero(home, nav) {
  const subj = home.next_subject;
  let title, text, label, target, arg = null;
  switch (home.next_action) {
    case "study":
      title = `${plural(home.next_count, "Karte ist", "Karten sind")} heute fällig`;
      text = subj ? `Am meisten in „${subj}“. Kurz und regelmäßig lernen merkt man sich am besten.` : "";
      label = "Weiter lernen"; target = "lernen"; arg = home.next_subject_id ?? null;
      break;
    case "make_cards":
      title = `„${subj}“ hat Material, aber noch keine Karten`;
      text = "Aus deinem Material lassen sich Lernkarten mit Quellenangabe erzeugen.";
      label = "Karten erzeugen"; target = "lernen";
      break;
    case "done":
      title = "Für heute ist alles geschafft";
      text = "Keine Karte ist fällig. Wie wäre es mit einem Lernzettel zum Durchlesen?";
      label = "Lernzettel ansehen"; target = "lernzettel";
      break;
    default:
      title = "Willkommen! Hol zuerst dein Lernmaterial rein";
      text = "PDFs, Word-Dateien, Folien oder deinen Moodle-Kurs. LearnBro liest den Text und merkt sich die Quelle.";
      label = "Material hinzufügen"; target = "material";
  }
  return h("section", { class: "card hero" },
    h("div", {}, h("h2", {}, title), h("p", {}, text)),
    h("button", { class: "primary big", id: "hero-go", onclick: () => nav.go(target, arg) }, label));
}

// Nächste Arbeit mit Countdown und dem heutigen Teil des Lernplans (#139).
const countdown = (d) => (d === 0 ? "heute" : d === 1 ? "morgen" : `in ${d} Tagen`);
function nextAssessment(n, nav) {
  if (!n) return null;
  return h("section", { class: "card next-assessment", "aria-label": "Nächste Arbeit" },
    h("div", { class: "row" }, h("h2", {}, n.title), h("span", { class: `tag ${n.days_left <= 7 ? "warn" : "muted"}`, id: "next-countdown" }, countdown(n.days_left))),
    h("p", { class: "hint" }, `${n.kind_label} · ${n.subject}`),
    n.today.length > 0 && h("p", { id: "next-today" }, h("b", {}, "Heute im Plan: "), n.today.join(", ")),
    n.note && h("p", { class: "hint", id: "next-note" }, n.note),
    h("button", { onclick: () => nav.go("arbeiten") }, "Zur Arbeit"));
}

function goalBar(home) {
  if (!home.daily_goal) return null;
  const done = home.today >= home.daily_goal;
  return h("div", { class: "card goal" },
    h("div", { class: "row" }, h("b", {}, done ? "Tagesziel geschafft 🎉" : "Tagesziel"),
      h("span", { class: "hint" }, `${home.today} von ${home.daily_goal} Karten`, home.goal_boost > 0 && ` (davon +${home.goal_boost} aus dem Lernplan)`)),
    h("progress", { max: home.daily_goal, value: Math.min(home.today, home.daily_goal), "aria-label": "Tagesziel" }));
}

function stats(home) {
  const total = (k) => home.subjects.reduce((n, s) => n + s[k], 0);
  const stat = (n, label) => h("div", { class: "stat" }, h("b", {}, n), h("span", {}, label));
  return h("div", { class: "stats" },
    stat(home.today, "heute gelernt"),
    ...(home.show_streak === false ? [] : [stat(home.streak_days, home.streak_days === 1 ? "Tag in Folge" : "Tage in Folge")]),
    stat(total("due"), "Karten fällig"),
    stat(total("items"), "Materialien"));
}

function aiHint(nav) {
  return h("section", { class: "card hero hint-card" },
    h("div", {}, h("h2", {}, "Noch keine KI eingerichtet"), h("p", {}, "Ohne KI kannst du lernen, aber keine neuen Karten, Lernzettel oder Antworten erzeugen.")),
    h("button", { onclick: () => nav.go("einstellungen") }, "KI einrichten"));
}

function weakList(weak) {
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
      h("div", {}, h("b", {}, w.title), h("div", { class: "hint" }, `${w.subject} · ${w.failures} von ${w.reviews} Antworten verfehlt (${w.percent} %)`)), btn);
  }));
}

function steps(home, nav, ai) {
  const hasMaterial = home.subjects.some((s) => s.chunks > 0);
  const hasCards = home.subjects.some((s) => s.cards > 0);
  const step = (done, title, hint, label = "Öffnen", target) =>
    h("li", { class: done ? "done" : "" },
      h("div", {}, title, h("small", {}, hint)),
      !done && h("button", { onclick: () => nav.go(target) }, label));
  const aiStep = ai && (ai.ready ? step(true, "KI einrichten", `Bereit: ${ai.model}`) :
    h("li", {},
      h("div", {}, "KI einrichten", h("small", {}, "Sie erzeugt Karten und beantwortet Fragen. Hast du einen Rechner mit starker Grafikkarte (ab etwa 8 GB Grafikspeicher)?")),
      h("span", { class: "row", role: "group", "aria-label": "Passende KI wählen" },
        h("button", { id: "hw-yes", title: "Läuft auf deinem Rechner, kostenlos und ohne dass Daten ins Internet gehen.", onclick: () => nav.go("einstellungen", "ollama") }, "Ja, lokal"),
        h("button", { id: "hw-no", title: "Claude oder OpenAI über das Internet. Material wird dafür an den Anbieter geschickt.", onclick: () => nav.go("einstellungen", "claude-code") }, "Nein, Cloud"))));
  return h("ol", { class: "steps" },
    aiStep,
    step(hasMaterial, "Material hinzufügen", "Dateien, Ordner oder ein Moodle-Kurs.", "Öffnen", "material"),
    step(hasCards, "Karten erzeugen", "Die KI macht daraus Lernkarten, jede mit Quelle.", "Öffnen", "lernen"),
    step(home.today > 0, "Täglich ein paar Minuten lernen", "Die App plant, wann du welche Karte wiedersehen solltest.", "Öffnen", "lernen"));
}

function subjectTable(home, nav) {
  const row = (s) => h("tr", {},
    h("td", {}, s.name),
    h("td", { class: "num" }, s.items),
    h("td", { class: "num" }, s.cards),
    h("td", { class: "num" }, s.due),
    h("td", {}, s.due > 0 && h("button", { onclick: () => nav.go("lernen", s.id) }, "Lernen")));
  return h("table", {},
    h("thead", {}, h("tr", {}, h("th", {}, "Fach"), h("th", { class: "num" }, "Materialien"), h("th", { class: "num" }, "Karten"), h("th", { class: "num" }, "Fällig"), h("th", {}))),
    h("tbody", {}, home.subjects.map(row)));
}
