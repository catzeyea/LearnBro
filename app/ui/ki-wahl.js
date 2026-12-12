// KI-Wahl für eine Aktion: Segment „Standard | Lokal | Claude | Andere“, Hinweis zu Kosten und
// Datenschutz (über `aiLine`) und „Als Standard für diese Aktion speichern“. Die letzte Wahl
// bleibt pro Aktion gemerkt. Der Wert ist die Anbieter-ID für `ai` an den Befehlen, oder null (= Einstellung).
import { call, friendly } from "./api.js";
import { aiLine } from "./ai-info.js";
import { h, toast } from "./dom.js";

const GROUPS = [
  ["", "Standard", "Die KI aus den Einstellungen für diese Aktion"],
  ["local", "Lokal", "Läuft auf deinem Rechner, nichts geht ins Internet"],
  ["claude", "Claude", "Cloud: Textausschnitte gehen an Anthropic"],
  ["other", "Andere", "OpenAI oder kompatibler Anbieter"],
];

/** Anbieter-ID zu einer Gruppe, bevorzugt einen eingerichteten (Claude: erst Abo, dann API-Key). */
function pick(group, providers) {
  const ready = (id) => providers.find((p) => p.id === id)?.ready;
  if (group === "local") return "ollama";
  if (group === "other") return "openai";
  if (group === "claude") return ready("claude-code") || !ready("claude") ? "claude-code" : "claude";
  return null;
}

/** `purpose`: chat | sheet | task | critic. */
export function kiWahl({ purpose, nav }) {
  const memKey = `learnbro.kiwahl.${purpose}`;
  let group = localStorage.getItem(memKey) ?? "";
  let providers = [];
  let subjectId = null;
  const listeners = [];
  const line = aiLine(purpose, nav);
  const seg = h("div", { class: "seg", role: "group", "aria-label": "KI für diese Aktion" });
  const save = h("input", { type: "checkbox", id: `kiwahl-save-${purpose}` });
  const saveRow = h("label", { class: "check", hidden: true }, save, " Als Standard für diese Aktion speichern");
  const value = () => pick(group, providers);

  async function persist() {
    if (!save.checked || !value()) return;
    try { await call("ai_set_task", { purpose, provider: value() }); toast("Als Standard für diese Aktion gespeichert."); }
    catch (e) { toast(friendly(e)); }
  }
  function draw() {
    seg.replaceChildren(...GROUPS.map(([g, label, hint]) => {
      const id = pick(g, providers);
      const p = providers.find((x) => x.id === id);
      const off = g !== "" && p && !p.ready;
      return h("button", { type: "button", class: g === group ? "primary" : "", "aria-pressed": String(g === group), "data-group": g, title: off ? `${hint}. Noch nicht eingerichtet.` : hint,
        onclick: async () => {
          group = g; localStorage.setItem(memKey, g); save.checked = false; draw();
          await refresh(subjectId); listeners.forEach((f) => f());
        } }, label, off && h("small", {}, " (nicht eingerichtet)"));
    }));
    saveRow.hidden = group === "";
  }
  async function refresh(sid = subjectId) {
    subjectId = sid;
    if (providers.length === 0) { try { providers = (await call("ai_status")).providers; } catch { /* ohne Liste */ } draw(); }
    return line.refresh(sid, value());
  }
  save.addEventListener("change", persist);
  draw();
  return {
    el: h("div", { class: "kiwahl" }, h("div", { class: "row" }, h("span", { class: "lbl" }, "KI:"), seg), saveRow, line.el),
    get value() { return value(); },
    refresh,
    onChange: (f) => listeners.push(f),
  };
}
