// Zuletzt genutzt: merkt sich auf diesem Gerät (localStorage), welche Lerneinheit und welche Fächer zuletzt offen waren.
// Gespeichert werden nur Art, Fach-Kennung und Anzeigename, keine Inhalte und keine Geheimnisse.
const KEY = "lb.recent";
const MAX = 4;

export function recents() {
  try { const v = JSON.parse(localStorage.getItem(KEY)); return Array.isArray(v) ? v.filter((r) => r && r.subjectId && r.name) : []; } catch { return []; }
}

/** Eintrag nach vorn setzen. `kind`: "lesson" (Karten lernen) oder "fach" (Fachseite). */
export function touchRecent(kind, subjectId, name) {
  if (!subjectId || !name) return;
  const rest = recents().filter((r) => !(r.kind === kind && r.subjectId === subjectId));
  try { localStorage.setItem(KEY, JSON.stringify([{ kind, subjectId, name, at: Date.now() }, ...rest].slice(0, MAX))); } catch { /* voll oder gesperrt: egal */ }
}

/** Zuletzt bearbeitete Lerneinheit (Karten eines Fachs), die es noch gibt und die fällige Karten hat. */
export function lastLesson(subjects) {
  for (const r of recents()) {
    if (r.kind !== "lesson") continue;
    const s = subjects.find((x) => x.id === r.subjectId);
    if (s && s.due > 0) return s;
  }
  return null;
}
