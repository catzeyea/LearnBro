// Ersatz für window.__TAURI__ im Browser-Test. Alle Daten SYNTHETISCH.
// Szenario wird per window.__SCENARIO gewählt: "leer" | "lernen" | "fertig".
(() => {
  const sc = window.__SCENARIO || "leer";
  const subjects = {
    leer: [],
    lernen: [
      { id: "s1", name: "LF7 (Testdaten)", items: 6, chunks: 120, cards: 40, due: 12, sheets: 1 },
      { id: "s2", name: "Wirtschaft (Testdaten)", items: 2, chunks: 30, cards: 10, due: 3, sheets: 0 },
    ],
    fertig: [{ id: "s1", name: "LF7 (Testdaten)", items: 6, chunks: 120, cards: 40, due: 0, sheets: 1 }],
  }[sc];
  const due = subjects.reduce((n, s) => n + s.due, 0);
  const handlers = {
    app_info: () => ({ app_version: "0.1.0", schema_version: 7, data_dir: "/tmp/x" }),
    home: () => ({
      subjects, today: sc === "lernen" ? 5 : 0, streak_days: sc === "lernen" ? 3 : 0,
      next_action: subjects.length === 0 ? "import" : due ? "study" : "done",
      next_subject: subjects[0]?.name ?? null, next_subject_id: subjects[0]?.id ?? null, next_count: due,
    }),
    study_queue: () => [
      { id: "c1", front: "Wofür steht OPC UA?", back: "Open Platform Communications Unified Architecture, ein Standard für Maschinenkommunikation.", sources: ["LA1 Blind-Doku.pdf, S. 3"] },
      { id: "c2", front: "Was beschreibt ein Lastenheft?", back: "Die Anforderungen des Auftraggebers.", sources: ["Skript.pdf, S. 7–8"] },
    ],
    study_answer: () => null,
    study_report: () => null,
    ...(window.__HANDLERS || {}),
  };
  window.__CALLS = [];
  window.__TAURI__ = { core: { invoke: async (cmd, args) => {
    window.__CALLS.push([cmd, args]);
    if (!handlers[cmd]) throw `Unbekannter Befehl ${cmd}`;
    return handlers[cmd](args);
  } } };
})();
