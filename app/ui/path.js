// Lernpfad auf der Startseite: Abschnitte mit farbigen Überschriften, runde Knoten in leichter Kurve.
import { h, plural } from "./dom.js";
import { icon } from "./icons.js";
import { sectionHead } from "./components/ui.js";
import { buildPath, LESSON_SIZE } from "./path-state.js";

const WAVE = [0, 1, 2, 1, 0, -1, -2, -1]; // Versatz je Knoten, als Klassen `pos-0` … `pos-4` (die App-CSP verbietet style-Attribute)
const ICONS = { done: "check", current: "play", later: "star" };

function start(node, nav) {
  if (node.kind === "import") nav.go("material");
  else if (node.kind === "make") nav.go("lernen");
  else if (node.kind === "rest") nav.goSubject(node.subjectId, "lernen");
  else { sessionStorage.setItem("learnbro.lernen.goal", String(LESSON_SIZE)); nav.go("lernen", node.subjectId); }
}

function nodeEl(node, n, nav) {
  const pos = WAVE[n % WAVE.length] + 2;
  const hint = node.state === "done" ? "geschafft" : node.state === "current" ? "als Nächstes empfohlen" : "später dran, du kannst trotzdem jetzt starten";
  const btn = h("button", { type: "button", class: `node ${node.state}`, "data-kind": node.kind, "aria-label": `${node.label}, ${hint}`,
    "aria-current": node.state === "current" ? "step" : null, onclick: () => start(node, nav) }, icon(node.kind === "lesson" || node.kind === "rest" ? ICONS[node.state] : node.kind === "make" ? "plus" : "inbox"));
  return h("li", { class: `pos-${pos}` },
    node.state === "current" && h("span", { class: "node-start", "aria-hidden": "true" }, "Start"),
    btn,
    h("span", { class: "node-label" }, node.label, node.cards && h("small", {}, plural(node.cards, "Karte", "Karten"))));
}

/** Der Lernpfad als Bereich. */
export function pathView(home, nav) {
  const sections = buildPath(home);
  if (sections.length === 0) return null;
  return h("section", { class: "path", id: "lernpfad", "aria-label": "Lernpfad" },
    sections.map(({ subject, tone, nodes }, si) => h("div", { class: "path-section", id: `path-${subject.id}` },
      sectionHead(subject.name, `Abschnitt ${si + 1} · ${plural(subject.due, "Karte", "Karten")} fällig`, tone),
      h("ol", { class: "path-nodes" }, nodes.map((nd, n) => nodeEl(nd, n, nav))))),
    h("p", { class: "hint path-note" }, "Der Pfad zeigt dir eine Reihenfolge, du musst ihr aber nicht folgen: Jede Lektion kannst du jederzeit antippen."));
}
