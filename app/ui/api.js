// Dünne Hülle um die Tauri-Befehle. Alle Daten kommen aus learnbro-core.
const tauri = window.__TAURI__;

export function call(cmd, args = {}) {
  if (!tauri) return Promise.reject("Diese Seite läuft außerhalb der LearnBro-App.");
  return tauri.core.invoke(cmd, args);
}

/** Abstand der Ortszeit zu UTC in Sekunden (Ost positiv). */
export const tzOffsetSecs = () => -new Date().getTimezoneOffset() * 60;

/** Fehlertext für Menschen, ohne Technik-Kauderwelsch. */
export function friendly(e) {
  const t = String(e?.message ?? e);
  return t.length > 300 ? t.slice(0, 300) + " …" : t;
}
