import { h } from "../dom.js";
import { startTour } from "../tour.js";
import { kiTutorial } from "../ki-hilfe.js";
import { startOnboarding } from "../onboarding.js";

const FAQ = [
  ["Wo liegen meine Daten?", "Alles liegt lokal auf deinem Rechner: Material, Karten, Lernzettel und Lernverlauf. Es gibt kein Konto bei LearnBro."],
  ["Was geht ins Internet?", "Nur wenn du eine Cloud-KI (Claude oder OpenAI) wählst und das Fach dafür freigegeben hast, werden Textstellen aus deinem Material an den Anbieter geschickt. Mit lokaler KI (Ollama) bleibt alles auf deinem Rechner. Moodle wird nur gelesen, nie verändert."],
  ["Was kostet das?", "LearnBro selbst ist kostenlos. Lokale KI kostet nichts. Claude über dein Abo zählt gegen dessen Limits, ein API-Key oder OpenAI wird pro Anfrage bezahlt. Unter Einstellungen → KI siehst du Verbrauch und Kosten."],
  ["Wie lerne ich damit?", "Material hinzufügen, Karten erzeugen, dann jeden Tag unter „Lernen“ die fälligen Karten durchgehen. Die App plant selbst, wann du eine Karte wiedersehen solltest. Kurz und regelmäßig wirkt besser als lange und selten."],
  ["Warum steht überall eine Quelle?", "Jede Karte, jeder Lernzettelabschnitt und jede Antwort zeigt auf die Stelle in deinem Material. So kannst du prüfen, ob die KI sich etwas ausgedacht hat. Was sich nicht belegen lässt, wird verworfen."],
  ["Wie wechsle ich die KI?", "Unter Einstellungen → KI auf „Einrichten“ bei einem Anbieter klicken und ihn aktiv setzen. Pro Aufgabe (z. B. Lernzettel) kannst du auch eine andere KI wählen. Die aktive KI steht immer unten im Menü."],
];

export async function render(root, nav) {
  root.replaceChildren(h("h1", {}, "Hilfe"),
    h("p", { class: "lead" }, "Hier richtest du die KI Schritt für Schritt ein, machst einen kurzen Rundgang durch die App und findest Antworten auf häufige Fragen."),
    kiTutorial(nav),
    h("section", { class: "card hero" },
      h("div", {}, h("h2", {}, "Rundgang"), h("p", {}, "Sieben kurze Schritte durch das Menü. Du kannst ihn jederzeit beenden.")),
      h("button", { id: "tour-start", class: "primary", onclick: () => startTour(nav) }, "Rundgang starten")),
    h("section", { class: "card hero" },
      h("div", {}, h("h2", {}, "Einführung"), h("p", {}, "Drei kurze Schritte: Material, Karten, täglich lernen.")),
      h("button", { id: "onb-again", onclick: () => startOnboarding() }, "Einführung ansehen")),
    h("h2", {}, "Häufige Fragen"),
    FAQ.map(([q, a]) => h("details", { class: "card faq" }, h("summary", {}, q), h("p", {}, a))),
    h("section", { class: "card" },
      h("div", { class: "row" }, h("div", {}, h("b", {}, "Erste Schritte"), h("div", { class: "hint" }, "Die Startliste auf „Heute“ wieder anzeigen.")),
        h("button", { id: "start-again", onclick: () => { localStorage.removeItem("lb.start.aus"); nav.go("heute"); } }, "Startliste einblenden"))));
}
