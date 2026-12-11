// Fehlermeldung mit Erklärung und einem Knopf zur passenden Stelle.
import { friendly } from "./api.js";
import { h } from "./dom.js";

// [Muster, Seite, Knopf, Erklärung]; die erste passende Regel gilt.
const RULES = [
  [/Moodle|Anmeldung/i, "material", "Zu „Material“ (Moodle-Anmeldung)", "Bei einem abgelaufenen Zugang hilft: bei Moodle abmelden und neu anmelden."],
  [/Modell|Key|Anbieter|Ollama|Verbindung|Embedding|Cloud|nicht eingerichtet|nicht angemeldet|Claude|OpenAI/i, "einstellungen", "KI-Einstellungen öffnen", "Prüfe, ob die KI eingerichtet ist und läuft, und ob das Fach für Cloud-KI freigegeben ist."],
  [/kein Material|kein lesbares|nichts, was/i, "material", "Material hinzufügen", "Importiere zuerst Dateien oder einen Moodle-Kurs."],
];

/** `nav` ist optional; ohne ihn gibt es nur Meldung und Erklärung. */
export function errorBox(e, nav) {
  const msg = friendly(e);
  const rule = RULES.find(([re]) => re.test(msg));
  return h("div", { class: "errbox", role: "alert" },
    h("p", { class: "error" }, msg),
    rule && h("p", { class: "hint" }, rule[3]),
    rule && nav && h("button", { onclick: () => nav.go(rule[1]) }, rule[2]));
}
