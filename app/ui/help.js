// Kleine Erklärungen zu Fachwörtern: ein „?“-Knopf klappt den Text direkt daneben auf.
import { h } from "./dom.js";

/** Begriff → kurze Erklärung in Alltagssprache. Wird in allen Ansichten benutzt. */
export const GLOSSARY = {
  modell: "Ein KI-Modell ist das „Gehirn“, das die Texte schreibt. Größere Modelle sind meist besser, brauchen aber mehr Rechenleistung oder kosten bei Cloud-Anbietern mehr.",
  embedding: "Ein Such-Modell (Embedding) wandelt Textstücke in Zahlen um, damit LearnBro zu einer Frage die passenden Stellen im Material findet. Es schreibt selbst keine Texte, ist klein und schnell.",
  cloud: "Cloud-KI läuft nicht auf deinem Rechner, sondern beim Anbieter (z. B. Anthropic oder OpenAI). Dafür gehen Textausschnitte aus deinem Material dorthin. Deshalb erlaubst du sie für jedes Fach einzeln.",
  lokal: "Lokal heißt: die KI läuft auf deinem eigenen Rechner. Nichts verlässt ihn, es kostet nichts, braucht aber eine halbwegs starke Grafikkarte oder Geduld.",
  token: "Token sind die Einheit, in der KI-Anbieter abrechnen: etwa ein Wortstück, grob vier Zeichen. Eingabe (dein Material) und Ausgabe (die Antwort) werden getrennt gezählt.",
  apikey: "Ein API-Key ist ein Passwort für den Anbieter-Account. LearnBro speichert ihn nur im Schlüsselbund deines Systems, nie in einer Datei, und schickt ihn nur an den eingetragenen Anbieter.",
  abo: "Mit einem Claude-Abo kannst du Claude Code auf deinem Rechner nutzen. LearnBro startet es für dich. Das zählt gegen die Limits deines Abos, ein Abo allein ist aber kein API-Zugang.",
  denktiefe: "Wie gründlich Claude nachdenkt, bevor es antwortet. Höher = bessere Antworten, aber langsamer und mehr Verbrauch.",
  sm2: "SM-2 ist das Verfahren, das bestimmt, wann du eine Karte wiedersehen sollst: Gewusste Karten kommen in immer größeren Abständen, schwere früher.",
  quelle: "Jede Karte und jeder Lernzettel-Abschnitt zeigt, aus welcher Stelle deines Materials er stammt. Ohne Quelle speichert LearnBro nichts.",
  chunk: "Ein Textstück ist ein Abschnitt aus deinem Material (grob eine Seite oder ein Kapitel). Karten und Antworten verweisen auf solche Stücke.",
};

/** Erklärt-Knopf. `term` ist ein Schlüssel aus GLOSSARY oder ein eigener Text. */
export function help(term, label = "Was ist das?") {
  const text = GLOSSARY[term] ?? term;
  const box = h("span", { class: "helptext", hidden: true, role: "note" }, text);
  const btn = h("button", { type: "button", class: "help", "aria-label": label, "aria-expanded": "false", title: label, onclick: () => {
    box.hidden = !box.hidden;
    btn.setAttribute("aria-expanded", String(!box.hidden));
  } }, "?");
  return h("span", { class: "helpwrap" }, btn, box);
}
