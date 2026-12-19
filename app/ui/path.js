// Lernpfad auf der Startseite: Abschnitte mit farbigen Überschriften, runde Knoten in leichter Kurve.
import { h, plural } from "./dom.js";
import { icon } from "./icons.js";
import { sectionHead } from "./components/ui.js";
import { buildPath, LESSON_SIZE, nodeStatus } from "./path-state.js";

const WAVE = [0, 1, 2, 1, 0, -1, -2, -1]; // Versatz je Knoten, als Klassen `pos-0` … `pos-4` (die App-CSP verbietet style-Attribute)
const ICONS = { done: "check", current: "play", later: "star" };

function start(node, nav) {
  if (node.kind === "import") nav.go("material");
  else if (node.kind === "make") nav.go("lernen");
  else if (node.kind === "rest") nav.goSubject(node.subjectId, "lernen");
  else { sessionStorage.setItem("learnbro.lernen.goal", String(LESSON_SIZE)); nav.go("lernen", node.subjectId); }
}

// Inhalt und Startaktion einer Station (#199): erscheint beim Antippen unter dem Pfad des Fachs.
function detail(node, subject) {
  const status = nodeStatus(node);
  const info = {
    lesson: node.state === "done" ? `Diese Lektion hast du heute geschafft. Du kannst die Karten trotzdem nochmal üben.`
      : `${plural(node.cards ?? LESSON_SIZE, "fällige Karte", "fällige Karten")} aus „${subject.name}“, eine Karte pro Bildschirm mit Rückmeldung am Ende.`,
    rest: `In „${subject.name}“ ist alles wiederholt. Du kannst deine Karten ansehen oder trotzdem üben.`,
    make: `„${subject.name}“ hat Material, aber noch keine Karten. LearnBro erzeugt sie mit KI, jede mit Quelle.`,
    import: `„${subject.name}“ hat noch kein Material. Füge Dateien oder einen Moodle-Kurs hinzu.`,
  }[node.kind];
  const action = node.kind === "make" ? "Karten erzeugen" : node.kind === "import" ? "Material hinzufügen" : node.kind === "rest" ? "Karten ansehen"
    : node.state === "done" ? "Nochmal üben" : node.started ? "Weitermachen" : "Lektion starten";
  return { status, info, action };
}

function nodeEl(node, n, nav, subject, open) {
  const pos = WAVE[n % WAVE.length] + 2;
  const status = nodeStatus(node);
  const hint = node.state === "current" ? "als Nächstes empfohlen" : node.state === "later" ? "später dran" : "";
  const btn = h("button", { type: "button", class: `node ${node.state}${node.started ? " started" : ""}`, "data-kind": node.kind, "data-status": status, "aria-label": `${node.label}, ${status}${hint ? `, ${hint}` : ""}`,
    "aria-current": node.state === "current" ? "step" : null, "aria-expanded": "false", onclick: () => open(node, btn) }, icon(node.kind === "lesson" || node.kind === "rest" ? ICONS[node.state] : node.kind === "make" ? "plus" : "inbox"));
  return h("li", { class: `pos-${pos}` },
    node.state === "current" && h("span", { class: "node-start", "aria-hidden": "true" }, node.started ? "Weiter" : "Start"),
    btn,
    h("span", { class: "node-label" }, node.label, h("small", { class: "node-status" }, status), node.cards && h("small", {}, plural(node.cards, "Karte", "Karten"))));
}

function sectionEl(subject, tone, nodes, si, nav) {
  const panel = h("div", { class: "node-detail", id: `detail-${subject.id}`, hidden: true, role: "region", "aria-live": "polite", "aria-label": `Station in ${subject.name}` });
  let openBtn = null;
  const close = () => { panel.hidden = true; openBtn?.setAttribute("aria-expanded", "false"); openBtn = null; };
  const open = (node, btn) => {
    if (openBtn === btn) { close(); return; }
    openBtn?.setAttribute("aria-expanded", "false");
    openBtn = btn; btn.setAttribute("aria-expanded", "true");
    const d = detail(node, subject);
    panel.replaceChildren(h("div", { class: "row" }, h("h3", {}, node.label), h("span", { class: `tag status-${d.status}` }, d.status)),
      h("p", {}, d.info),
      h("div", { class: "row" }, h("button", { type: "button", class: "primary", id: `node-go-${subject.id}`, onclick: () => start(node, nav) }, d.action),
        h("button", { type: "button", class: "link", onclick: () => { const b = openBtn; close(); b?.focus(); } }, "Schließen")));
    panel.hidden = false;
  };
  const sec = h("div", { class: "path-section", id: `path-${subject.id}` },
    sectionHead(subject.name, `Abschnitt ${si + 1} · ${plural(subject.due, "Karte", "Karten")} fällig`, tone),
    h("ol", { class: "path-nodes" }, nodes.map((nd, n) => nodeEl(nd, n, nav, subject, open))), panel);
  sec.addEventListener("keydown", (e) => { if (e.key === "Escape" && openBtn) { const b = openBtn; close(); b.focus(); } });
  return sec;
}

/** Der Lernpfad als Bereich. */
export function pathView(home, nav) {
  const sections = buildPath(home);
  if (sections.length === 0) return null;
  return h("section", { class: "path", id: "lernpfad", "aria-label": "Lernpfad" },
    sections.map(({ subject, tone, nodes }, si) => sectionEl(subject, tone, nodes, si, nav)),
    h("p", { class: "hint path-note" }, "Tippe eine Station an, um zu sehen, was dich erwartet. Der Pfad zeigt eine Reihenfolge, du musst ihr aber nicht folgen."));
}
