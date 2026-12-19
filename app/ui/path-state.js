// Lernpfad: Zustand und Aufbau. Eine Lektion ist ein Stapel von bis zu 10 fälligen Karten eines Fachs.
// Welche Lektionen heute schon geschafft sind, merkt sich das Gerät (Tageszähler je Fach). Keine Geheimnisse, nur Zähler.
export const LESSON_SIZE = 10;
const MAX_NODES = 5;
const KEY = "lb.path.done";
const TONES = ["", "blue", "orange", "purple"];

const today = () => { const d = new Date(); return `${d.getFullYear()}-${d.getMonth() + 1}-${d.getDate()}`; };
function read() {
  try { const v = JSON.parse(localStorage.getItem(KEY)); return v?.day === today() ? v : { day: today(), by: {} }; } catch { return { day: today(), by: {} }; }
}
export const lessonsDoneToday = (subjectId) => read().by[subjectId] ?? 0;
/** Eine abgeschlossene Lektion für das Fach vermerken (die begonnene Lektion ist damit fertig). */
export function recordLesson(subjectId) {
  const v = read(); v.by[subjectId] = (v.by[subjectId] ?? 0) + 1;
  if (v.begun) delete v.begun[subjectId];
  localStorage.setItem(KEY, JSON.stringify(v));
}
/** Heute begonnen, aber noch nicht abgeschlossen? */
export const lessonBegun = (subjectId) => !!read().begun?.[subjectId];
/** Vermerken: im Fach wurde heute eine Lektion begonnen (mindestens eine Karte bewertet). */
export function markBegun(subjectId) {
  const v = read(); v.begun = { ...v.begun, [subjectId]: true };
  localStorage.setItem(KEY, JSON.stringify(v));
}

/**
 * Pfad aus den Heute-Daten bauen. Abschnitt je Fach, Knoten je Lektion.
 * Zustände: `done` (heute geschafft), `current` (als Nächstes empfohlen), `later` (später dran, aber frei wählbar).
 */
export function buildPath(home) {
  return home.subjects.map((s, i) => {
    const tone = TONES[i % TONES.length];
    const done = Math.min(lessonsDoneToday(s.id), MAX_NODES);
    const nodes = [];
    const begun = lessonBegun(s.id);
    for (let n = 0; n < done; n++) nodes.push({ state: "done", label: `Lektion ${n + 1}`, kind: "lesson", subjectId: s.id });
    if (s.cards > 0) {
      const left = Math.min(Math.ceil(s.due / LESSON_SIZE), Math.max(MAX_NODES - done, 0));
      for (let n = 0; n < left; n++) nodes.push({ state: n === 0 ? "current" : "later", started: n === 0 && begun, label: `Lektion ${done + n + 1}`, kind: "lesson", subjectId: s.id,
        cards: Math.min(LESSON_SIZE, s.due - n * LESSON_SIZE) });
      if (left === 0 && done === 0) nodes.push({ state: "done", label: "Alles wiederholt", kind: "rest", subjectId: s.id });
    } else if (s.chunks > 0) {
      nodes.push({ state: "current", label: "Karten erzeugen", kind: "make", subjectId: s.id });
    } else {
      nodes.push({ state: "current", label: "Material hinzufügen", kind: "import", subjectId: s.id });
    }
    return { subject: s, tone, nodes };
  });
}

/** Status einer Station als Text: abgeschlossen, begonnen oder offen (nie nur Farbe). */
export const nodeStatus = (node) => (node.state === "done" ? "abgeschlossen" : node.started ? "begonnen" : "offen");
