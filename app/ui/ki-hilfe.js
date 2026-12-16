// Hilfe: geführte KI-Einrichtung. Der Nutzer wählt einen Weg, LearnBro prüft und erledigt den Rest
// mit denselben Panels wie in den Einstellungen (Ollama laden, Claude Code prüfen, Key speichern).
import { call, friendly } from "./api.js";
import { h } from "./dom.js";
import { claudeCodePanel, claudePanel, ollamaPanel, openaiPanel } from "./ki-panels.js";

const PATHS = [
  { id: "ollama", icon: "🖥️", title: "Lokal auf meinem Rechner", tag: "kostenlos · privat",
    text: "Die KI läuft mit Ollama bei dir. Nichts geht ins Internet. Du brauchst eine halbwegs starke Grafikkarte (ab etwa 8 GB Grafikspeicher).",
    steps: ["Installiere Ollama von ollama.com/download und starte es.", "Klicke unten auf „Neu prüfen“, falls Ollama noch nicht erkannt wird.", "LearnBro prüft deinen Rechner, empfiehlt ein Modell und lädt es auf Knopfdruck herunter (mehrere GB).", "Lade dazu das kleine Such-Modell, damit „Fragen stellen“ funktioniert, und klicke auf „Übernehmen“."],
    panel: ollamaPanel, cloud: false },
  { id: "claude-code", icon: "✨", title: "Claude mit meinem Abo", tag: "kein API-Key nötig",
    text: "Du hast ein Claude-Abo (Pro, Max oder Ultra)? Dann nutzt LearnBro dein installiertes Claude Code. Es zählt gegen die Limits deines Abos.",
    steps: ["Installiere Claude Code (Anleitung: code.claude.com/docs/en/quickstart).", "Öffne ein Terminal, starte „claude“ und melde dich mit deinem Abo an. LearnBro sieht deine Zugangsdaten nie.", "Klicke unten auf „Neu prüfen“. LearnBro erkennt die Anmeldung selbst.", "Wähle bei Bedarf Modell und Denktiefe und klicke auf „Übernehmen und verwenden“."],
    panel: claudeCodePanel, cloud: true },
  { id: "claude", icon: "🔑", title: "Claude mit API-Key", tag: "Abrechnung pro Anfrage",
    text: "Für Claude ohne Claude Code. Ein normales Claude-Abo enthält keinen API-Zugang, der Key kommt aus der Anthropic Console.",
    steps: ["Erstelle in der Anthropic Console (platform.claude.com) einen API-Key und lade dort Guthaben auf.", "Füge den Key unten ein. LearnBro prüft ihn kostenlos und legt ihn im Schlüsselbund deines Systems ab."],
    panel: claudePanel, cloud: true },
  { id: "openai", icon: "🌐", title: "OpenAI oder anderer Anbieter", tag: "OpenAI, OpenRouter, Mistral, Groq, Gemini …",
    text: "Für alle Anbieter mit OpenAI-kompatibler Schnittstelle, auch lokale Server wie LM Studio.",
    steps: ["Wähle unten deinen Anbieter. Dort steht, wo du den API-Key erstellst.", "Füge den Key ein und klicke auf „Verbinden und Modelle laden“.", "Wähle ein Modell aus der Liste und klicke auf „Übernehmen und verwenden“."],
    panel: openaiPanel, cloud: true },
];

/** Karte „KI einrichten“ für die Hilfeseite. */
export function kiTutorial(nav) {
  const status = h("p", { class: "ai-now", id: "kihilfe-status", "aria-live": "polite" });
  const picks = h("div", { class: "picker", role: "group", "aria-label": "Welche KI möchtest du nutzen?" });
  const detail = h("div", { class: "kihilfe-detail", id: "kihilfe-detail" });
  const advice = h("p", { class: "hint", id: "kihilfe-advice", "aria-live": "polite" });
  let current = null;

  async function refreshStatus() {
    try {
      const st = await call("ai_status");
      status.replaceChildren(h("span", { class: `chip ${st.ready ? (st.local ? "local" : "cloud") : "off"}` }, st.ready ? (st.local ? "lokal" : "Cloud") : "nicht bereit"), " ",
        st.ready ? `Aktuell verwendet: ${st.model}` : "Noch ist keine KI bereit. Such dir unten einen Weg aus, dann geht es Schritt für Schritt.");
    } catch { status.replaceChildren(); }
  }

  function choose(id) {
    current = PATHS.find((p) => p.id === id);
    for (const b of picks.querySelectorAll("button")) b.setAttribute("aria-pressed", String(b.dataset.path === id));
    const box = h("div", { class: "setup", id: "kihilfe-panel" });
    const test = h("button", { id: "kihilfe-test", onclick: async () => {
      test.disabled = true; result.className = "hint"; result.textContent = "Teste die KI …";
      try { result.className = "ok"; result.textContent = `✓ ${await call("ai_test")}`; } catch (e) { result.className = "error"; result.textContent = friendly(e); }
      test.disabled = false;
    } }, "KI jetzt testen");
    const result = h("p", { "aria-live": "polite" });
    const reload = async () => { await refreshStatus(); nav.refreshAi?.(); current.panel(box, reload); };
    detail.replaceChildren(h("section", { class: "card" },
      h("h3", {}, current.title),
      h("ol", { class: "howto" }, current.steps.map((s) => h("li", {}, s))),
      box,
      h("div", { class: "row" }, test, h("span", { class: "hint" }, "Prüft, ob die gewählte Standard-KI antwortet.")),
      result,
      current.cloud && h("p", { class: "hint warn" }, "Cloud-KI bekommt nur Material aus Fächern, die du erlaubst: in den Einstellungen oder direkt bei einer Aktion, die die KI braucht."),
      h("div", { class: "row" }, h("button", { class: "link", onclick: () => nav.go("einstellungen") }, "Alle KI-Einstellungen öffnen"))));
    current.panel(box, reload);
  }

  for (const p of PATHS) {
    picks.append(h("button", { type: "button", class: "pick", "data-path": p.id, id: `kihilfe-${p.id}`, "aria-pressed": "false", onclick: () => choose(p.id) },
      h("span", { class: "pick-ico", "aria-hidden": "true" }, p.icon), h("b", {}, p.title), h("span", { class: "tag muted" }, p.tag), h("span", { class: "hint" }, p.text)));
  }
  const recommend = h("button", { id: "kihilfe-recommend", onclick: async () => {
    recommend.disabled = true; advice.textContent = "Prüfe deinen Rechner …";
    try {
      const i = await call("ollama_info");
      const strong = (i.vram_gb ?? 0) >= 8 && !i.slow_warning;
      advice.textContent = strong
        ? `Dein Rechner (${i.gpu ?? "Grafikkarte"}, ${Math.round(i.vram_gb)} GB Grafikspeicher) ist stark genug für lokale KI. Das ist kostenlos und privat.`
        : "Dein Rechner hat keine passende Grafikkarte für lokale KI, sie wäre sehr langsam. Mit einem Claude-Abo oder einem API-Key geht es deutlich schneller.";
      choose(strong ? "ollama" : "claude-code");
    } catch (e) { advice.textContent = friendly(e); }
    recommend.disabled = false;
  } }, "Entscheide für mich");

  refreshStatus();
  return h("section", { class: "card", id: "ki-tutorial", "aria-label": "KI einrichten" },
    h("h2", {}, "KI einrichten, Schritt für Schritt"),
    h("p", {}, "LearnBro braucht eine KI, die Karten, Lernzettel und Antworten schreibt. Such dir einen Weg aus. Prüfen, Herunterladen und Speichern übernimmt LearnBro für dich."),
    status, picks,
    h("div", { class: "row" }, recommend, advice),
    detail);
}
