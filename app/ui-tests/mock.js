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
      subjects, daily_goal: (window.__GOAL ?? 20) + (window.__NEXT ? 10 : 0), goal_boost: window.__NEXT ? 10 : 0, today: sc === "lernen" ? 5 : 0, streak_days: sc === "lernen" ? 3 : 0,
      next_action: subjects.length === 0 ? "import" : due ? "study" : "done",
      next_subject: subjects[0]?.name ?? null, next_subject_id: subjects[0]?.id ?? null, next_count: due,
    }),
    assessment_next: () => window.__NEXT ?? null,
    topic_suggestions: () => ["Netzwerke", "Lastenheft", "OPC UA"],
    assessment_upcoming: () => (window.__NEXT ? [{ id: window.__NEXT.id, title: window.__NEXT.title, kind_label: "Klassenarbeit", subject: "LF7", days_left: window.__NEXT.days_left, topics_total: 5, topics_done: 2 }, { id: "a2", title: "Test 3", kind_label: "Test", subject: "LF5", days_left: 20, topics_total: 0, topics_done: 0 }] : []),
    settings_get_goal_from_plan: () => window.__GFP !== false, settings_set_goal_from_plan: (a) => { window.__GFP = a.on; return a.on; },
    study_queue: () => [
      { id: "c1", front: "Wofür steht OPC UA?", back: "Open Platform Communications Unified Architecture, ein Standard für Maschinenkommunikation.", sources: ["LA1 Blind-Doku.pdf, S. 3"] },
      { id: "c2", front: "Was beschreibt ein Lastenheft?", back: "Die Anforderungen des Auftraggebers.", sources: ["Skript.pdf, S. 7–8"] },
    ],
    assessment_list: (a) => (window.__ASM = window.__ASM || []).filter((x) => !a.subjectId || x.subject_id === a.subjectId).sort((x, y) => (x.due_date ?? "9") < (y.due_date ?? "9") ? -1 : 1).map((x) => ({ done_topics: [], grade: null, result_notes: "", materials: [], probes: window.__PROBES?.[x.id] ?? [], ...x, subject: subjects.find((s) => s.id === x.subject_id)?.name ?? "", kind_label: x.kind, days_left: x.due_date ? Math.round((Date.parse(x.due_date) - Date.parse("2026-12-12")) / 86400000) : null })),
    assessment_create: (a) => { if (!a.input.title.trim()) throw "Bitte einen Titel eingeben"; (window.__ASM = window.__ASM || []).push({ id: `a${window.__ASM.length + 1}`, status: "entwurf", ...a.input, title: a.input.title.trim(), due_date: a.input.due_date }); return `a${window.__ASM.length}`; },
    assessment_update: (a) => { Object.assign(window.__ASM.find((x) => x.id === a.id), a.input); return null; },
    assessment_topic_done: (a) => { const x = window.__ASM.find((y) => y.id === a.id); x.done_topics = (x.done_topics ?? []).filter((t) => t !== a.topic); if (a.done) x.done_topics.push(a.topic); return null; },
    assessment_result: (a) => { Object.assign(window.__ASM.find((y) => y.id === a.id), { grade: a.grade, result_notes: a.notes, status: "geschrieben" }); return null; },
    assessment_plan: (a) => { const x = window.__ASM.find((y) => y.id === a.id); const open = x.topics.filter((t) => !(x.done_topics ?? []).includes(t)); return { open_topics: open.length, tight: open.length > 6, no_time: false, days: open.map((t, i) => ({ offset: i, date: `2026-12-${String(12 + i).padStart(2, "0")}`, entries: [{ topic: t, phase: i === open.length - 1 && open.length > 2 ? "review" : "learn" }] })) }; },
    topic_search: (a) => { window.__SPOTS = [{ id: "h1", topic: "TCP", priority: "must", priority_label: "Muss", reason: "Lehrkraft nannte es", done: false, model: "Ollama (gpt-oss:20b)", sources: ["Skript.pdf, S. 3"] },
      { id: "h2", topic: "Netzwerke", priority: "could", priority_label: "Kann", reason: "Vertiefung", done: false, model: "Ollama (gpt-oss:20b)", sources: ["LA1 Blind-Doku.pdf, S. 7"] }]; return { recommendations: 2, gaps: 1, dropped: [], fixed: 0, model: "Ollama (gpt-oss:20b)" }; },
    topic_hits: () => ({ hits: window.__SPOTS ?? [], gaps: window.__SPOTS ? [{ topic: "OSI-Modell", hint: "Dazu habe ich kein passendes Material gefunden." }] : [] }),
    topic_hit_done: (a) => { window.__SPOTS.find((x) => x.id === a.hitId).done = a.done; return null; },
    photo_recognize: () => ({ text: "Ohmsches Gesetz: U = R * I", warning: "Nur sehr wenig Text erkannt. Prüfe den Text unten und ergänze, was fehlt." }),
    photo_save: (a) => { const x = window.__ASM.find((y) => y.id === a.id); (x.materials = x.materials ?? []).push(`${a.title} (Foto)`); return "i9"; },
    assessment_lights: (a) => (window.__ASM.find((y) => y.id === a.id)?.topics ?? []).map((t, i) => ({ topic: t, light: ["red", "yellow", "green", "gray"][i % 4], label: ["Unsicher", "Teils sicher", "Sicher", "Noch keine Daten"][i % 4], cards: 3, answers: 10, failures: [5, 2, 0, 0][i % 4], explanation: i % 4 === 0 ? "5 von 10 Antworten waren falsch (50 %). Das ist eine Schätzung." : "Erklärung zu " + t })),
    exam_make: (a) => { window.__EXAM_MAKE = a; if (a.title) { window.__QUIZ = true; return { exam_id: "e1", title: a.title, questions: 2, dropped: [], fixed: 0, time_limit_minutes: null, model: "Ollama (gpt-oss:20b)" }; } return { exam_id: "ex9", title: "Übungsblatt: " + (a.value || "Fach"), questions: a.count, dropped: [], fixed: 0, time_limit_minutes: a.minutes, model: "Ollama (gpt-oss:20b)" }; },
    exam_crosscheck: (a) => { window.__CROSS = a; return { model: "Claude (claude-test)", local: false, checks: [
      { question_id: "q1", prompt: "Wie viele Hosts hat ein /26-Netz?", verdict: "match", other_answer: "62", reference: "62", note: "Beide wählen dieselbe Antwort." },
      { question_id: "q2", prompt: "Wie groß ist ein VLAN-Tag?", verdict: "differs", other_answer: "4 Byte", reference: "2 Byte", note: "Die zweite KI nennt 4 Byte." },
      { question_id: "q3", prompt: "Erkläre TCP.", verdict: "unclear", other_answer: "Verbindungsorientiert", reference: "Siehe Skript", note: "" }] }; },
    probe_make: (a) => { (window.__PROBES = window.__PROBES || {})[a.id] = [{ id: "ex1", title: "Probearbeit: Klassenarbeit 2b", minutes: a.minutes }]; return { exam_id: "ex1", title: "Probearbeit: Klassenarbeit 2b", questions: a.count, dropped: [], fixed: 0, time_limit_minutes: a.minutes, model: "Ollama (gpt-oss:20b)" }; },
    assessment_delete: (a) => { window.__ASM = window.__ASM.filter((x) => x.id !== a.id); return null; },
    stats_overview: () => ({ days: Array.from({ length: 30 }, (_, i) => ({ day: 20800 + i, cards: i >= 23 ? [5, 0, 12, 8, 20, 3, 14][i - 23] : 0, secs: i >= 23 ? [300, 0, 900, 600, 1500, 200, 1000][i - 23] : 0 })), streak_days: window.__STREAK_ON === false ? 0 : 3, show_streak: window.__SHOWSTREAK !== false, due_now: 15, learned_cards: 22, total_cards: 50 }),
    study_session_save: () => null, settings_get_streak: () => window.__SHOWSTREAK !== false, settings_set_streak: (a) => { window.__SHOWSTREAK = a.show; return a.show; },
    subject_create: (a) => { if (!a.name.trim()) throw "Fachname ist leer"; const s = { id: "s9", name: a.name.trim(), items: 0, chunks: 0, cards: 0, due: 0, sheets: 0 }; subjects.push(s); return { id: s.id, name: s.name }; },
    subject_rename: (a) => { subjects.find((s) => s.id === a.subjectId).name = a.name; return null; },
    subject_delete: (a) => { const s = subjects.find((x) => x.id === a.subjectId); if (s.items) throw "Das Fach hat noch Material"; subjects.splice(subjects.indexOf(s), 1); return null; },
    list_subjects: () => subjects.map((s) => ({ id: s.id, name: s.name })),
    pick_path: () => "/home/test/Berufsschule/LF7",
    import_preview: () => ({ importable: [{ title: "Folien Woche 1.pdf", size: 2500000 }, { title: "Mitschrift.txt", size: 4000 }],
      skipped: [{ title: "Setup.msi", reason: "Dateityp .msi wird nicht importiert" }], total_bytes: 2504000 }),
    import_run: () => ({ ignored: [], entries: [
      { title: "Folien Woche 1.pdf", outcome: "new", detail: "42 Textstücke" },
      { title: "Mitschrift.txt", outcome: "unchanged", detail: "" },
      { title: "Setup.msi", outcome: "skipped", detail: "Dateityp .msi wird nicht importiert" }] }),
    sheet_list: () => [{ id: "h1", title: "LF7 Lernzettel Netzwerke", created_at: 1760000000, stale: false }],
    sheet_get: (a) => ({ id: a.id, title: "LF7 Lernzettel Netzwerke", model: a.id === "h2" ? "Claude (claude-sonnet-5-5, effort high)" : "Ollama (gpt-oss:20b)", model_kind: a.id === "h2" ? "cloud" : "local", sections: [
      { heading: "OPC UA", body_html: "<p><strong>OPC UA</strong> ist ein Standard für Maschinenkommunikation.</p><ul><li>plattformunabhängig</li><li>sicher</li></ul>", sources: ["LA1 Blind-Doku.pdf, S. 3"] },
      { heading: "Lastenheft", body_html: "<p>Beschreibt die Anforderungen des Auftraggebers.</p>", sources: ["Skript.pdf, S. 7–8"] }] }),
    sheet_export: () => "/home/test/Lernzettel.html",
    chat_ask: () => ({ text: "Ein Lastenheft beschreibt, was der Auftraggeber will [1]. Das Pflichtenheft sagt, wie der Auftragnehmer es umsetzt [2].",
      sources: [{ n: 1, title: "Skript.pdf", pages: "S. 7" }, { n: 2, title: "Skript.pdf", pages: "S. 8–9" }], uncited: false }),
    ai_status: () => ({ providers: [["ollama", "Ollama (lokal)"], ["claude", "Claude (API-Key)"], ["claude-code", "Claude Code (Abo)"], ["openai", "OpenAI-kompatibel"]].map(([id, label]) => ({ id, label, active: id === (window.__PROV || "ollama"), ready: id === (window.__PROV || "ollama") ? window.__AI_READY !== false : (window.__READY || ["ollama", "claude"]).includes(id),
        problem: (window.__READY || ["ollama", "claude"]).includes(id) || id === (window.__PROV || "ollama") && window.__AI_READY !== false ? null : "noch nicht eingerichtet" })),
      ready: window.__AI_READY !== false, problem: window.__AI_READY === false ? "kein Modell gewählt" : null,
      model: (window.__PROV || "ollama") === "ollama" ? "Ollama (gpt-oss:20b)" : "Claude (claude-test)", local: (window.__PROV || "ollama") === "ollama", embedder_ready: true,
      subjects: subjects.map((s) => ({ id: s.id, name: s.name, cloud_allowed: !!(window.__CLOUD_OK || {})[s.id] })),
      purposes: [["chat", "Fach-Chat"], ["sheet", "Lernzettel"], ["task", "Übungsaufgaben"], ["critic", "Kritik"]].map(([purpose, label]) => {
        const id = (window.__TASKPROV || {})[purpose] || window.__PROV || "ollama"; const local = id === "ollama";
        return { purpose, label, provider_id: id, provider_label: id, custom: !!(window.__TASKPROV || {})[purpose], ready: window.__AI_READY !== false,
          problem: window.__AI_READY === false ? "kein Modell gewählt" : null, model: local ? "Ollama (gpt-oss:20b)" : "Claude (claude-test)", local };
      }), data_dir: "/home/test/.local/share/learnbro" }),
    ai_set_task: (a) => { (window.__TASKPROV = window.__TASKPROV || {})[a.purpose] = a.provider || undefined; },
    ai_usage: (a) => window.__USAGE_REPORT || ({ month: a.month, lines: [
      { provider: "ollama", model: "gpt-oss:20b", cloud: false, calls: 12, input_tokens: 48000, output_tokens: 9000, cost: null, currency: null, missing_price: false },
      { provider: "claude", model: "claude-test", cloud: true, calls: 4, input_tokens: 20000, output_tokens: 3000, cost: window.__PRICE ? 0.105 : null, currency: window.__PRICE ? "EUR" : null, missing_price: !window.__PRICE }],
      totals: window.__PRICE ? [["EUR", 0.105]] : [], prices: window.__PRICE ? [{ model: "claude-test", input_per_mtok: 3, output_per_mtok: 15, currency: "EUR" }] : [] }),
    ai_price_set: (a) => { if (!(a.input >= 0)) throw "Preise müssen Zahlen ab 0 sein."; window.__PRICE = a; }, ai_price_remove: () => { window.__PRICE = null; },
    ai_set_provider: (a) => { window.__PROV = a.id; }, ai_set_cloud: (a) => { (window.__CLOUD_OK = window.__CLOUD_OK || {})[a.subjectId] = a.allowed; return null; }, ai_test: () => "Ollama (gpt-oss:20b): bereit",
    items_of: () => [{ id: "i1", title: "Skript.pdf", section: null }, { id: "i2", title: "LA1 Blind-Doku.pdf", section: null }],
    estimate_run: (a) => (window.__EST ? window.__EST(a) : { chunks: 42, chars: 9800, approx_tokens: 2450, calls_min: 2, calls_max: 3, approximate: a.kind === "topic",
      blocker: null, model: "Ollama (gpt-oss:20b)", local: true, ready: true, problem: null, cloud_allowed: false, input_cost: null }),
    make_cards: () => ({ count: 3, dropped: ["Karte 4: keine gültige Quelle", "Karte 5: Duplikat einer vorhandenen Karte"], fixed: 2, ids: ["n1", "n2", "n3"], model: "Ollama (gpt-oss:20b)",
      usage: window.__USAGE || { calls: 3, input_tokens: 5200, output_tokens: 900, cloud: false, cost: null, unpriced: false } }),
    cards_by_ids: (a) => a.ids.map((id, i) => ({ id, front: `Neue Frage ${i + 1} (Testdaten)?`, back: `Antwort ${i + 1}.`, sources: ["Skript.pdf, S. 7"], flagged: null })),
    cards_discard: (a) => a.ids.length, sheet_discard: () => null,
    ai_partner: () => (window.__NO_PARTNER ? { first: { provider_id: "ollama", provider_label: "Ollama", model: "Ollama (gpt-oss:20b)", local: true, ready: true }, partner: null }
      : { first: { provider_id: "ollama", provider_label: "Ollama", model: "Ollama (gpt-oss:20b)", local: true, ready: true }, partner: { provider_id: "claude", provider_label: "Claude", model: "Claude (claude-test)", local: false, ready: true } }),
    opinion_compare: (a) => ({ a: [{ text: "Ein Lastenheft beschreibt, was der Auftraggeber will [1].", differs: false }, { text: "Das Pflichtenheft sagt, wie der Auftragnehmer es umsetzt [2].", differs: true }],
      b: [{ text: "Ein Lastenheft beschreibt, was der Auftraggeber will [1].", differs: false }, { text: "Das Pflichtenheft ist die technische Antwort darauf [2].", differs: true }] }),
    opinion_feedback: () => { window.__VOTES = (window.__VOTES || 0) + 1; return window.__VOTES >= 5 ? "Bei 4 von 5 Vergleichen war die lokale KI für Fragen mindestens so gut wie die Cloud-KI. Dafür reicht lokal vermutlich." : null; },
    opinion_summary: () => null,
    sheet_review: () => ({ problems: ["Abschnitt „OPC UA“: „sicher“ steht nicht in den Quellen."], model: "Claude (claude-test)" }),
    ai_provider_status: (a) => ({ purpose: "run", label: "Dieser Lauf", provider_id: a.id, provider_label: a.id, custom: true, ready: window.__AI_READY !== false, problem: null,
      model: a.id === "ollama" ? "Ollama (gpt-oss:20b)" : "Claude (claude-test)", local: a.id === "ollama" }),
    make_sheet: () => ({ count: 6, dropped: [], fixed: 0, ids: ["h2"], model: "Ollama (gpt-oss:20b)", usage: window.__USAGE || { calls: 2, input_tokens: 3000, output_tokens: 700, cloud: false, cost: null, unpriced: false } }),
    moodle_status: () => (window.__MOODLE_IN ? { logged_in: true, base_url: "https://moodle.test/", username: "alek" } : { logged_in: false, base_url: "https://moodle.test/", username: "" }),
    moodle_login: (a) => { if (a.password === "falsch") throw "Anmeldung abgelehnt: Benutzername oder Passwort stimmt nicht."; window.__MOODLE_IN = true; return "Testmoodle"; },
    moodle_logout: () => { window.__MOODLE_IN = false; },
    moodle_courses: () => [{ id: 4052, name: "LF7", fullname: "Lernfeld 7 Netzwerke (Testdaten)" }, { id: 9, name: "WiSo", fullname: "WiSo" }],
    moodle_import: () => ({ ignored: [], entries: [{ title: "Folien.pdf", outcome: "new", detail: "12 Textstücke" }] }),
    weak_topics: () => (sc === "lernen" ? [{ subject_id: "s1", subject: "LF7 (Testdaten)", item_id: "i1", title: "Skript.pdf", reviews: 12, failures: 7, percent: 58 }] : []),
    material_list: () => [
      { id: "i1", title: "Skript.pdf", section: "Woche 1", kind: "file", status: "parsed", reason: null, chunks: 42 },
      { id: "i2", title: "Setup.msi", section: null, kind: "file", status: "skipped", reason: "Dateityp .msi wird nicht importiert", chunks: 0 }],
    material_preview: () => "Ein Lastenheft beschreibt die Anforderungen des Auftraggebers …",
    moodle_check: () => ({ new: ["Neue Folien.pdf"], changed: ["Skript.pdf"], no_course: false }),
    moodle_update: () => ({ ignored: [], entries: [{ title: "Neue Folien.pdf", outcome: "new", detail: "9 Textstücke" }] }),
    exam_list: () => [{ id: "e1", title: "Übungsblatt Netzwerke (Testdaten)", questions: 2, stale: false, created_at: 1760000000 }],
    exam_load: () => (window.__QUIZ ? { title: "Quiz: Subnetting", time_limit_minutes: null, total_points: 8, tasks: [
      { id: "q1", kind: "mc", prompt: "Welcher Standard dient der Maschinenkommunikation?", points: 4, choices: ["HTTP", "OPC UA", "SMTP"] },
      { id: "q3", kind: "mc", prompt: "Wie viele Hosts hat ein /26-Netz?", points: 4, choices: ["62", "64", "30"] }] } : {title: "Übungsblatt Netzwerke (Testdaten)", time_limit_minutes: 30, total_points: 8, tasks: [
      { id: "q1", kind: "mc", prompt: "Welcher Standard dient der Maschinenkommunikation?", points: 4, choices: ["HTTP", "OPC UA", "SMTP"] },
      { id: "q2", kind: "free", prompt: "Erkläre den Unterschied zwischen Lastenheft und Pflichtenheft.", points: 4, choices: [] }] }),
    exam_solution: (a) => (a.questionId === "q3" ? { solution: "2⁶ − 2 = 62", note: null, sources: ["Subnetting.pdf, S. 3"], max_points: 4, auto_points: a.answer === "a" ? 4 : 0, correct_choice: 0 } : a.questionId === "q1"
      ? { solution: "OPC UA", note: null, sources: ["Skript.pdf, S. 3"], max_points: 4, auto_points: a.answer === "b" ? 4 : 0, correct_choice: 1 }
      : { solution: "Das Lastenheft nennt die Wünsche des Auftraggebers, das Pflichtenheft die Umsetzung.", note: null, sources: ["Skript.pdf, S. 7"], max_points: 4, auto_points: null, correct_choice: null }),
    exam_save_result: (a) => { window.__SAVED = a; return { attempt_id: "att1", got: 4, total: 8, percent: 50, grade: 4 }; }, exam_history: () => (window.__SAVED ? [{ id: "att1", exam_id: "e1", exam_title: "Übung", finished_at: 1760000000, duration_secs: 600, timed_out: false, got: 4, total: 8, grade: 4 }] : []), exam_to_cards: () => 1, exam_flag: () => null,
    exam_grade: (a) => ({ percent: a.total ? (100 * a.got) / a.total : 0, grade: a.got / a.total >= 0.92 ? 1 : a.got / a.total >= 0.5 ? 4 : 5 }),
    ollama_info: () => ({ url: "http://127.0.0.1:11434", reachable: !window.__NO_OLLAMA, error: null, models: [{ name: "gpt-oss:20b", size_bytes: 13000000000, embedding: false }, { name: "qwen3:8b", size_bytes: 5200000000, embedding: false }],
      chat_model: null, embed_model: null, suggested_chat: "gpt-oss:20b", ram_gb: 32, vram_gb: 16, gpu: "Testkarte (synthetisch)", recommended: "gpt-oss:20b",
      recommendation_reason: "Mit 16 GB VRAM passt gpt-oss:20b komplett in die Grafikkarte.", slow_warning: false }),
    ollama_apply: () => null, ollama_pull: () => null, claude_connect: (a) => { if (a.key === "falsch") throw "Der Key wurde abgelehnt."; return "Claude (claude-test)"; },
    claude_code_info: () => (window.__CC || { program: "claude", installed: true, version: "9.9.9 (Claude Code)", error: null, logged_in: true, method: "claude.ai", subscription: true, model: null, effort: null,
      active: window.__PROV === "claude-code", aliases: [["sonnet", "Sonnet: für leichtere Aufgaben"], ["opus", "Opus: Empfehlung"], ["haiku", "Haiku: schnell"], ["fable", "Fable: stärkstes Modell"]], efforts: ["low", "medium", "high", "xhigh", "max"] }),
    claude_code_apply: (a) => { window.__PROV = "claude-code"; if (window.__CC) window.__CC.active = true; },
    openai_info: () => ({ base_url: window.__OA?.base_url ?? "https://api.openai.com/v1/", preset: window.__OA?.preset ?? "openai", model: window.__OA?.model ?? null, json_mode: "schema", has_key: !!window.__OA?.has_key, local: false, active: window.__PROV === "openai",
      presets: [["openai", "https://api.openai.com/v1", "https://platform.openai.com/api-keys", false], ["openrouter", "https://openrouter.ai/api/v1", "https://openrouter.ai/keys", false], ["omniroute", "http://localhost:20128/v1", "lokales Gateway", false], ["lmstudio", "http://localhost:1234/v1", "lokal, kein Key nötig", true]].map(([name, base_url, hint, local]) => ({ name, base_url, hint, local })) }),
    openai_connect: (a) => { if (a.key === "falsch") throw "KI-Anbieter 401: API-Key ungültig"; if (!a.key && (!/localhost/.test(a.baseUrl) || /:20128/.test(a.baseUrl)) && !window.__OA?.has_key) throw "Bitte den API-Key des Anbieters eingeben."; return ["gpt-synth-1", "gpt-synth-2", "mini-synth"]; },
    openai_apply: () => { window.__PROV = "openai"; window.__OA = { ...(window.__OA || {}), model: "gpt-synth-2", has_key: true }; return "OpenAI (gpt-synth-2)"; },
    openai_forget: () => { window.__OA = { ...(window.__OA || {}), has_key: false }; },
    claude_has_key: () => false, claude_forget: () => null,
    settings_get_goal: () => window.__GOAL ?? 20, settings_set_goal: (a) => { window.__GOAL = a.goal; return a.goal; },
    cards_list: () => [
      { id: "c1", front: "Wofür steht OPC UA?", back: "Open Platform Communications Unified Architecture.", sources: ["LA1 Blind-Doku.pdf, S. 3"], flagged: null, model: "Ollama (gpt-oss:20b)", model_kind: "local" },
      { id: "c2", front: "Was ist ein Lastenheft?", back: "Falsch beantwortet im Test.", sources: ["Skript.pdf, S. 7"], flagged: "Antwort falsch", model: null, model_kind: null }],
    sheet_regenerate: () => ({ count: 4, dropped: [], fixed: 0, ids: ["h2"], model: "Claude (claude-sonnet-5-5, effort high)", usage: { calls: 3, input_tokens: 1200, output_tokens: 800, cloud: true, cost: null, unpriced: true } }),
    flag_stats: () => [{ model: "Ollama (gpt-oss:20b)", model_kind: "local", kind: "card", flagged: 2, total: 20 }, { model: "unbekannt", model_kind: null, kind: "card", flagged: 0, total: 5 }, { model: "Claude (claude-sonnet-5-5, effort high)", model_kind: "cloud", kind: "section", flagged: 0, total: 8 }],
    cards_restore: () => null,
    study_answer: () => ({ algo: null, due: 0, last_review: null, algo_state: "" }), study_undo: () => null, card_edit: (a) => { if (!a.front.trim()) throw "Frage und Antwort dürfen nicht leer sein"; return null; },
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
