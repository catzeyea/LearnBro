// Lernpfad auf der Startseite: Abschnitte mit farbigen Überschriften, runde Knoten in leichter Kurve.
// Ein Tap auf eine Station klappt darunter ihren Inhalt mit der Startaktion auf.
import { h, plural } from "./dom.js";
import { icon } from "./icons.js";
import { sectionHead } from "./components/ui.js";
import { buildPath, LESSON_SIZE } from "./path-state.js";

const WAVE = [0, 1, 2, 1, 0, -1, -2, -1]; // Versatz je Knoten, als Klassen `pos-0` … `pos-4` (die App-CSP verbietet style-Attribute)
const ICONS = { done: "check", current: "play", later: "star" };

const statusOf = (node) => (node.state === "done" ? "Abgeschlossen" : node.begun ? "Begonnen" : "Offen");

function start(node, nav) {
  if (node.kind === "import") nav.go("material");
  else if (node.kind === "make") nav.go("lernen");
  else if (node.kind === "rest") nav.goSubject(node.subjectId, "lernen");
  else { sessionStorage.setItem("learnbro.lernen.goal", String(LESSON_SIZE)); nav.go("lernen", node.subjectId); }
}

/** Inhalt und Aktion einer Station. */
function content(node) {
  if (node.kind === "import") return ["Zu diesem Fach gibt es noch kein Material.", "Material hinzufügen"];
  if (node.kind === "make") return ["Aus deinem Material lassen sich Lernkarten erzeugen.", "Karten erzeugen"];
  if (node.kind === "rest") return ["Heute ist keine Karte fällig.", "Karten ansehen"];
  if (node.state === "done") return ["Diese Lektion hast du heute geschafft.", "Noch eine Runde"];
  const cards = plural(node.cards, "fällige Karte", "fällige Karten");
  return [`${cards} zum Wiederholen.`, node.begun ? "Weiterlernen" : "Lektion starten"];
}

function detail(node, subject, nav) {
  const [text, label] = content(node);
  // Ohne fällige Karten gäbe es keine Runde: dann führt der Knopf zur Fachseite.
  const target = node.state === "done" && node.kind === "lesson" && subject.due === 0 ? { ...node, kind: "rest" } : node;
  return h("li", { class: "node-detail" },
    h("div", { class: "card", role: "region", "aria-label": `${node.label} in ${subject.name}` },
      h("h3", {}, node.label),
      h("p", { class: "hint" }, `${subject.name} · ${statusOf(node)}`),
      h("p", {}, text),
      h("button", { type: "button", class: "primary node-go", onclick: () => start(target, nav) }, target === node ? label : "Karten ansehen")));
}

/** Station antippen: Details darunter zeigen; nochmal antippen schließt sie. Es ist immer nur eine offen. */
function toggle(btn, node, subject, nav) {
  const wasOpen = btn.getAttribute("aria-expanded") === "true";
  const path = btn.closest(".path");
  path.querySelector(".node-detail")?.remove();
  for (const b of path.querySelectorAll(".node")) b.setAttribute("aria-expanded", "false");
  if (wasOpen) return;
  btn.setAttribute("aria-expanded", "true");
  const box = detail(node, subject, nav);
  btn.closest("li").after(box);
  box.querySelector(".node-go").focus();
}

function nodeEl(node, n, subject, nav) {
  const pos = WAVE[n % WAVE.length] + 2;
  const status = statusOf(node);
  const hint = node.state === "current" ? `${status}, als Nächstes empfohlen` : status;
  const btn = h("button", { type: "button", class: `node ${node.state}${node.begun ? " begun" : ""}`, "data-kind": node.kind, "aria-label": `${node.label}, ${hint}`,
    "aria-expanded": "false", "aria-current": node.state === "current" ? "step" : null, onclick: () => toggle(btn, node, subject, nav) },
    icon(node.kind === "lesson" || node.kind === "rest" ? ICONS[node.state] : node.kind === "make" ? "plus" : "inbox"));
  return h("li", { class: `pos-${pos}` },
    node.state === "current" && h("span", { class: "node-start", "aria-hidden": "true" }, node.begun ? "Weiter" : "Start"),
    btn,
    h("span", { class: "node-label" }, node.label,
      node.cards && h("small", {}, plural(node.cards, "Karte", "Karten")),
      h("small", { class: "node-status" }, status)));
}

/** Der Lernpfad als Bereich. */
export function pathView(home, nav) {
  const sections = buildPath(home);
  if (sections.length === 0) return null;
  return h("section", { class: "path", id: "lernpfad", "aria-label": "Lernpfad" },
    sections.map(({ subject, tone, nodes }, si) => h("div", { class: "path-section", id: `path-${subject.id}` },
      sectionHead(subject.name, `Abschnitt ${si + 1} · ${plural(subject.due, "Karte", "Karten")} fällig`, tone),
      h("ol", { class: "path-nodes" }, nodes.map((nd, n) => nodeEl(nd, n, subject, nav))))),
    h("p", { class: "hint path-note" }, "Der Pfad zeigt dir eine Reihenfolge, du musst ihr aber nicht folgen: Jede Station kannst du jederzeit antippen."));
}
