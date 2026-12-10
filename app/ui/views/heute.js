import { call, tzOffsetSecs, friendly } from "../api.js";
import { errorBox } from "../errors.js";
import { h, plural, toast } from "../dom.js";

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
  root.append(hero(home, nav), goalBar(home), stats(home));
  if (home.subjects.length === 0 || home.subjects.every((s) => s.chunks === 0)) {
    root.append(h("h2", {}, "So startest du"), steps(home, nav, ai));
  } else {
    if (ai && !ai.ready) root.append(aiHint(nav));
    if (weak.length > 0) root.append(h("h2", {}, "Hier hakt es noch"), weakList(weak));
    root.append(h("h2", {}, "Deine Fächer"), subjectTable(home, nav));
  }
}

function hero(home, nav) {
  const subj = home.next_subject;
  let title, text, label, target;
  switch (home.next_action) {
    case "study":
      title = `${plural(home.next_count, "Karte ist", "Karten sind")} heute fällig`;
      text = subj ? `Am meisten in „${subj}“. Kurz und regelmäßig lernen merkt man sich am besten.` : "";
      label = "Jetzt lernen"; target = "lernen";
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
    h("button", { class: "primary big", onclick: () => nav.go(target) }, label));
}

function goalBar(home) {
  if (!home.daily_goal) return null;
  const done = home.today >= home.daily_goal;
  return h("div", { class: "card goal" },
    h("div", { class: "row" }, h("b", {}, done ? "Tagesziel geschafft 🎉" : "Tagesziel"),
      h("span", { class: "hint" }, `${home.today} von ${home.daily_goal} Karten`)),
    h("progress", { max: home.daily_goal, value: Math.min(home.today, home.daily_goal), "aria-label": "Tagesziel" }));
}

function stats(home) {
  const total = (k) => home.subjects.reduce((n, s) => n + s[k], 0);
  const stat = (n, label) => h("div", { class: "stat" }, h("b", {}, n), h("span", {}, label));
  return h("div", { class: "stats" },
    stat(home.today, "heute gelernt"),
    stat(home.streak_days, home.streak_days === 1 ? "Tag in Folge" : "Tage in Folge"),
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
  const step = (done, title, hint, label, target) =>
    h("li", { class: done ? "done" : "" },
      h("div", {}, title, h("small", {}, hint)),
      !done && h("button", { onclick: () => nav.go(target) }, label));
  return h("ol", { class: "steps" },
    ai && step(ai.ready, "KI einrichten", ai.ready ? `Bereit: ${ai.model}` : "Sie erzeugt Karten und beantwortet Fragen. Lokal geht kostenlos.", "Öffnen", "einstellungen"),
    step(hasMaterial, "Material hinzufügen", "Dateien, Ordner oder ein Moodle-Kurs.", "Öffnen", "material"),
    step(hasCards, "Karten erzeugen", "Die KI macht daraus Lernkarten, jede mit Quelle.", "Öffnen", "lernen"),
    step(false, "Täglich ein paar Minuten lernen", "Die App plant, wann du welche Karte wiedersehen solltest.", "Öffnen", "lernen"));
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
