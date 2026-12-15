import { call, friendly } from "../api.js";
import { h, toast } from "../dom.js";
import { aiTag } from "../ai-info.js";
import { fmtElapsed, progress } from "../progress.js";
import { help } from "../help.js";
import { claudeCodePanel, claudePanel, ollamaPanel, openaiPanel } from "../ki-panels.js";

const TABS = [["ki", "KI"], ["daten", "Konten"], ["lernen", "Lernen"], ["privacy", "Datenschutz"], ["usage", "Verbrauch & Kosten"], ["about", "Über"]];
const failed = new Set(); // Anbieter, deren letzter Test fehlschlug (Zustand „Fehler“)
let lastTab = "ki";

// Beschreibung der Anbieter für den Vergleich: wofür er gut ist, was er kostet, was er braucht.
const PROVIDER = {
  ollama: { title: "Lokal mit Ollama", pills: ["kostenlos", "bleibt auf deinem Rechner"], points: ["Die KI läuft auf deinem Rechner, nichts geht ins Internet.", "Braucht eine starke Grafikkarte, sonst ist sie langsam."], setup: ollamaPanel },
  "claude-code": { title: "Claude über dein Abo", pills: ["Claude-Abo nötig", "Cloud"], points: ["Nutzt dein Claude-Abo über Claude Code, kein API-Key.", "Zählt gegen die Limits deines Abos."], setup: claudeCodePanel },
  claude: { title: "Claude über API-Key", pills: ["bezahlt pro Anfrage", "Cloud"], points: ["Key aus der Anthropic Console.", "Ein Claude-Abo allein reicht dafür nicht."], setup: claudePanel },
  openai: { title: "OpenAI und kompatible", pills: ["bezahlt pro Anfrage", "Cloud (oder lokal)"], points: ["OpenAI, OpenRouter, Mistral, Groq, Gemini oder ein lokaler Server wie LM Studio.", "Gut, wenn dein Rechner für lokale KI zu schwach ist."], setup: openaiPanel },
};
const PURPOSES = { chat: "Fach-Chat (Fragen stellen)", sheet: "Lernzettel", task: "Karten und Übungsaufgaben", critic: "Prüf-Durchlauf (Kritik)" };

export async function render(root, nav) {
  root.replaceChildren(h("h1", {}, "Einstellungen"),
    h("p", { class: "lead" }, "Hier wählst du die KI, legst den Datenschutz fest und siehst, was Zugangsdaten und Daten betrifft."));
  let st;
  try { st = await call("ai_status"); } catch (e) { root.append(h("p", { class: "error", role: "alert" }, friendly(e))); return; }

  const reload = () => { nav?.refreshAi(); return render(root, nav); };
  const panels = { ki: () => kiTab(st, reload, nav), privacy: () => privacyTab(st), lernen: lernenTab, daten: () => datenTab(st, nav, reload), usage: () => usageTab(), about: () => aboutTab(st) };
  const body = h("div", { class: "tabbody", role: "tabpanel" });
  const bar = h("div", { class: "tabs", role: "tablist", "aria-label": "Bereiche der Einstellungen" });
  const buttons = TABS.map(([id, label]) => h("button", { type: "button", role: "tab", id: `tab-${id}`, "aria-selected": "false", tabindex: "-1", onclick: () => show(id) }, label));
  buttons.forEach((b) => bar.append(b));
  bar.addEventListener("keydown", (e) => {
    const i = buttons.findIndex((b) => b.getAttribute("aria-selected") === "true");
    const j = e.key === "ArrowRight" ? (i + 1) % buttons.length : e.key === "ArrowLeft" ? (i - 1 + buttons.length) % buttons.length : -1;
    if (j >= 0) { e.preventDefault(); buttons[j].focus(); buttons[j].click(); }
  });
  async function show(id) {
    lastTab = id;
    TABS.forEach(([t], k) => { const sel = t === id; buttons[k].setAttribute("aria-selected", String(sel)); buttons[k].tabIndex = sel ? 0 : -1; });
    body.setAttribute("aria-labelledby", `tab-${id}`);
    body.replaceChildren(await panels[id]());
  }
  root.append(bar, body);
  await show(panels[lastTab] ? lastTab : "ki");
}

// ---------- KI ----------

function kiTab(st, reload, nav) {
  const box = h("div", {});
  const active = st.providers.find((p) => p.active)?.id;
  let editing = PROVIDER[nav?.arg] ? nav.arg : active;
  const result = h("div", { class: "hint", "aria-live": "polite" });
  const setup = h("div", { class: "setup" });
  const drawSetup = () => {
    setup.replaceChildren();
    const meta = PROVIDER[editing];
    if (meta) meta.setup(setup, reload);
  };

  const cards = st.providers.map((p) => {
    const m = PROVIDER[p.id] ?? { title: p.label, pills: [], points: [] };
    const status = p.active && st.ready ? h("p", { class: "ok" }, `✓ Wird verwendet: ${st.model}`)
      : p.ready ? h("p", { class: "hint" }, "Eingerichtet.")
        : h("p", { class: "hint warn" }, `Noch nicht eingerichtet: ${p.problem ?? "bitte einrichten"}`);
    const state = failed.has(p.id) ? ["error", "Fehler"] : p.ready ? ["ready", "bereit"] : ["off", "nicht eingerichtet"];
    return h("div", { class: `prov${p.active ? " active" : ""}`, "data-provider": p.id, "data-state": state[0] },
      h("h3", {}, m.title, " ", h("span", { class: `state ${state[0]}` }, state[0] === "ready" ? "✓ " : state[0] === "error" ? "⚠ " : "○ ", state[1])),
      h("div", { class: "row" }, m.pills.map((t) => h("span", { class: "chip" }, t))),
      h("ul", {}, m.points.map((t) => h("li", {}, t))), status,
      h("div", { class: "row" },
        h("button", { onclick: () => { editing = p.id; drawSetup(); setup.scrollIntoView?.({ block: "nearest" }); } }, p.ready ? "Einstellungen" : "Einrichten"),
        !p.active && p.ready && h("button", { class: "primary", onclick: async () => {
          try { await call("ai_set_provider", { id: p.id }); await reload(); } catch (e) { toast(friendly(e)); }
        } }, "Als Standard verwenden")));
  });

  const test = h("button", { disabled: !st.ready, onclick: async () => {
    test.disabled = true;
    const p = progress({ title: "Teste die KI …", note: "Bei lokalen Modellen kann der erste Start etwas dauern (Modell wird geladen)." });
    result.replaceChildren(p.el);
    try { const a = await call("ai_test"); failed.delete(active); result.replaceChildren(`Antwort: ${a} (${fmtElapsed(p.stop())})`); }
    catch (e) { p.stop(); if (active) failed.add(active); result.replaceChildren(`Hat nicht geklappt: ${friendly(e)}`); }
    test.disabled = false;
  } }, "Standard-KI testen");

  const statusLine = st.ready
    ? h("p", { class: "ok" }, `✓ Standard-KI bereit: ${st.model}. `, st.local ? "Alles bleibt auf deinem Rechner." : "Textausschnitte aus erlaubten Fächern gehen an diesen Anbieter.")
    : h("p", { class: "warn" }, `Standard-KI noch nicht eingerichtet: ${st.problem}`);

  box.append(
    wizard(st, reload),
    h("section", { class: "card" }, h("h2", {}, "Welche KI soll arbeiten?"),
      h("p", { class: "hint" }, "Die KI schreibt Karten, Lernzettel und Antworten. Du kannst mehrere einrichten und pro Aufgabe wechseln."),
      h("details", { class: "more" }, h("summary", {}, "Welche passt zu mir?"),
        h("ul", {},
          h("li", {}, h("b", {}, "Starke Grafikkarte (ca. 16 GB VRAM)"), ": lokal mit Ollama, kostenlos und privat. Beim Einrichten prüft LearnBro deinen Rechner."),
          h("li", {}, h("b", {}, "Keine starke Grafikkarte, aber ein Claude-Abo"), ": Claude über dein Abo."),
          h("li", {}, h("b", {}, "Keine starke Grafikkarte, kein Abo"), ": Claude per API-Key oder OpenAI, bezahlt pro Anfrage. Die Kosten siehst du unten."))),
      h("div", { class: "provgrid" }, cards), statusLine,
      h("div", { class: "row" }, test), result,
      !st.embedder_ready && h("p", { class: "hint warn" }, "Für „Fragen stellen“ fehlt noch ein Such-Modell.", help("embedding", "Was ist ein Such-Modell?"), " Es wird bei der lokalen Einrichtung (Ollama) mit eingerichtet.")),
    h("section", { class: "card" }, h("h2", {}, "Einrichtung: ", PROVIDER[editing]?.title ?? ""), setup),
    purposeCard(st, reload));
  drawSetup();
  return box;
}

// ---------- Assistent ----------

const CHOICES = [["ollama", "Lokal (Ollama)", "kostenlos, bleibt auf deinem Rechner"], ["claude-code", "Claude mit Abo", "über Claude Code, ohne API-Key"], ["claude", "Claude mit API-Key", "bezahlt pro Anfrage"]];

function wizard(st, reload) {
  const sec = h("section", { class: "card wizard", id: "wizard" });
  let choice = null;
  const draw = () => {
    const step1 = h("fieldset", { class: "choices" }, h("legend", {}, "1. Was möchtest du verwenden?"),
      CHOICES.map(([id, label, note]) => h("label", { class: "choice" },
        h("input", { type: "radio", name: "wiz", value: id, checked: choice === id, onchange: () => { choice = id; draw(); } }), ` ${label} `, h("span", { class: "hint" }, note))));
    sec.replaceChildren(h("h2", {}, "KI einrichten (Assistent)"), step1);
    if (!choice) return;
    const setupBox = h("div", { class: "setup" });
    PROVIDER[choice].setup(setupBox, reload);
    const check = h("p", { class: "hint", id: "wiz-check", "aria-live": "polite" }, "Noch nicht geprüft.");
    const test = h("p", { class: "hint", id: "wiz-test", "aria-live": "polite" });
    const testBtn = h("button", { class: "primary", id: "wiz-test-btn", disabled: true, onclick: async () => {
      testBtn.disabled = true;
      test.textContent = "Teste …";
      try { await call("ai_set_provider", { id: choice }); const a = await call("ai_test"); failed.delete(choice); test.textContent = `✓ ${a}`; }
      catch (e) { failed.add(choice); test.textContent = `Hat nicht geklappt: ${friendly(e)}`; }
      testBtn.disabled = false;
    } }, "KI testen");
    
    const recheck = h("button", { id: "wiz-recheck", onclick: async () => {
      try {
        const fresh = await call("ai_status");
        const p = fresh.providers.find((x) => x.id === choice);
        check.className = p?.ready ? "ok" : "hint warn";
        check.textContent = p?.ready ? "✓ Bereit." : `○ Noch nicht bereit: ${p?.problem ?? "bitte die Schritte oben erledigen"}`;
        testBtn.disabled = !p?.ready;
      } catch (e) { check.textContent = friendly(e); }
    } }, "Neu prüfen");
    sec.append(h("h3", {}, "2. Einrichten und prüfen"), setupBox, h("div", { class: "row" }, recheck, check),
      h("h3", {}, "3. Testen"), h("div", { class: "row" }, testBtn, test));
  };
  draw();
  return sec;
}

function purposeCard(st, reload) {
  const defaultLabel = st.providers.find((p) => p.active)?.label ?? "Standard";
  const rows = st.purposes.map((p) => {
    const sel = h("select", { id: `task-${p.purpose}`, "aria-label": PURPOSES[p.purpose] ?? p.label },
      h("option", { value: "" }, p.purpose === "critic" ? "Dieselbe KI wie beim Schreiben" : `Standard (${defaultLabel})`),
      ...st.providers.filter((x) => x.ready || x.id === p.provider_id && p.custom).map((x) => h("option", { value: x.id }, x.label)));
    sel.value = p.custom ? p.provider_id : "";
    sel.addEventListener("change", async () => {
      try { await call("ai_set_task", { purpose: p.purpose, provider: sel.value || null }); toast("Gespeichert."); reload(); }
      catch (e) { toast(friendly(e)); sel.value = p.custom ? p.provider_id : ""; }
    });
    return h("label", { class: "field" }, h("span", { class: "lbl" }, PURPOSES[p.purpose] ?? p.label), sel,
      h("span", { class: "hint" }, p.ready ? `Gerade: ${p.model} (${p.local ? "lokal" : "Cloud"})` : `Nicht bereit: ${p.problem ?? "bitte einrichten"}`));
  });
  return h("section", { class: "card" }, h("h2", {}, "KI pro Aufgabe"),
    h("p", { class: "hint" }, "Standardmäßig arbeitet überall dieselbe KI. Du kannst z. B. lokal schreiben lassen und nur die Prüfung gegen die Quellen an eine stärkere Cloud-KI geben. Es erscheinen nur eingerichtete Anbieter."),
    h("div", { class: "form grid" }, rows));
}

// ---------- Verbrauch und Kosten ----------

const num = new Intl.NumberFormat("de-DE");
const money = (v, cur) => `${v.toLocaleString("de-DE", { minimumFractionDigits: 4, maximumFractionDigits: 4 })} ${cur}`;

function usageTab() { return h("div", {}, usageCard(), flagStatsCard()); }

// Fehlerhaft gemeldet je KI (#142): zeigt, welche KI für welche Inhalte verlässlicher ist.
function flagStatsCard() {
  const out = h("div", {});
  const KIND = { card: "Karten", question: "Aufgaben", section: "Lernzettel-Abschnitte" };
  (async () => {
    let rows;
    try { rows = await call("flag_stats"); } catch (e) { out.replaceChildren(h("p", { class: "error" }, friendly(e))); return; }
    if (rows.length === 0) { out.replaceChildren(h("p", { class: "hint" }, "Noch nichts erzeugt.")); return; }
    out.replaceChildren(h("table", { class: "usage", id: "flagstats" }, h("thead", {}, h("tr", {}, ["KI", "Inhalt", "Gemeldet", "Erzeugt", "Quote"].map((t) => h("th", { scope: "col" }, t)))),
      h("tbody", {}, rows.map((r) => h("tr", {}, h("td", {}, aiTag(r.model === "unbekannt" ? null : r.model, r.model_kind)), h("td", {}, KIND[r.kind] ?? r.kind),
        h("td", {}, num.format(r.flagged)), h("td", {}, num.format(r.total)), h("td", {}, r.total ? `${Math.round((100 * r.flagged) / r.total)} %` : "–"))))));
  })();
  return h("section", { class: "card", "aria-label": "Fehlerhaft je KI" }, h("h2", {}, "Fehlerhaft gemeldet je KI"),
    h("p", { class: "hint" }, "Hilft zu entscheiden, welche KI für welche Aufgabe reicht. Gemeldet wird über „Fehlerhaft“ beim Lernen und in Prüfungen."), out);
}

const THRESHOLD_KEY = "learnbro.usage.threshold";

function usageCard() {
  const out = h("div", {});
  const period = h("select", { id: "usage-period", "aria-label": "Zeitraum" }, h("option", { value: "month" }, "laufender Monat"), h("option", { value: "all" }, "gesamt"));
  async function draw() {
    let r;
    try { r = await call("ai_usage", { month: period.value === "month" }); } catch (e) { out.replaceChildren(h("p", { class: "error" }, friendly(e))); return; }
    if (r.lines.length === 0) { out.replaceChildren(h("p", { class: "hint" }, "Noch nichts aufgezeichnet. Sobald die KI arbeitet, erscheint hier der Verbrauch.")); return; }
    const priceRow = (l) => {
      const inp = h("input", { type: "number", min: "0", step: "any", "aria-label": `Eingabepreis ${l.model}`, placeholder: "Eingabe" });
      const outp = h("input", { type: "number", min: "0", step: "any", "aria-label": `Ausgabepreis ${l.model}`, placeholder: "Ausgabe" });
      const cur = h("input", { type: "text", value: "EUR", size: "4", "aria-label": `Währung ${l.model}` });
      const save = h("button", { onclick: async () => {
        try { await call("ai_price_set", { model: l.model, input: Number(inp.value), output: Number(outp.value), currency: cur.value }); toast("Preis gespeichert."); draw(); }
        catch (e) { toast(friendly(e)); }
      } }, "Speichern");
      return h("div", { class: "row" }, "Preis je 1 Mio. Token:", inp, outp, cur, save);
    };
    const byProv = new Map();
    for (const l of r.lines) byProv.set(l.provider, (byProv.get(l.provider) ?? 0) + l.input_tokens + l.output_tokens);
    const max = Math.max(1, ...byProv.values());
    const limit = Number(localStorage.getItem(THRESHOLD_KEY));
    const total = r.totals.reduce((a, [, v]) => a + v, 0);
    out.replaceChildren(
      limit > 0 && total > limit && h("p", { class: "hint warn", role: "alert", id: "usage-warn" }, `Achtung: Die geschätzten Kosten (${money(total, r.totals[0][0])}) liegen über deiner Warnschwelle von ${limit}.`),
      h("figure", { class: "chart", "aria-label": "Token je Anbieter" },
        h("figcaption", { class: "hint" }, `Token je Anbieter (${period.value === "month" ? "laufender Monat" : "gesamt"}). Die genauen Werte stehen in der Tabelle darunter.`),
        [...byProv].map(([name, n]) => h("div", { class: "bar-row" }, h("span", { class: "bar-name" }, name),
          bar(Math.round((n / max) * 100), `${name}: ${num.format(n)} Token`), h("span", { class: "bar-val" }, num.format(n))))),
      h("table", { class: "usage" }, h("thead", {}, h("tr", {}, ["KI", "Modell", "Aufrufe", "Token ein", "Token aus", "Kosten"].map((t) => h("th", { scope: "col" }, t)))),
        h("tbody", {}, r.lines.map((l) => h("tr", {},
          h("td", {}, `${l.provider} ${l.cloud ? "(Cloud)" : "(lokal)"}`), h("td", {}, l.model), h("td", { class: "n" }, num.format(l.calls)),
          h("td", { class: "n" }, num.format(l.input_tokens)), h("td", { class: "n" }, num.format(l.output_tokens)),
          h("td", {}, !l.cloud ? "keine (lokal)" : l.cost != null ? money(l.cost, l.currency) : "kein Preis hinterlegt"))))),
      r.totals.map(([cur, v]) => h("p", { class: "ok" }, `Summe geschätzt: ${money(v, cur)}`)),
      r.lines.filter((l) => l.missing_price).map((l) => h("div", {}, h("p", { class: "hint warn" }, `Für „${l.model}“ fehlt der Preis. Du findest ihn in der Preisliste deines Anbieters:`), priceRow(l))),
      r.prices.length > 0 && h("details", { class: "more" }, h("summary", {}, "Hinterlegte Preise"), h("ul", { class: "plain" }, r.prices.map((p) => h("li", { class: "row" },
        `${p.model}: ${p.input_per_mtok} / ${p.output_per_mtok} ${p.currency} je 1 Mio. Token (Eingabe / Ausgabe)`,
        h("button", { class: "link", onclick: async () => { try { await call("ai_price_remove", { model: p.model }); draw(); } catch (e) { toast(friendly(e)); } } }, "Entfernen"))))));
  }
  period.addEventListener("change", draw);
  draw();
  return h("section", { class: "card" }, h("h2", {}, "Verbrauch und Kosten", help("token", "Was sind Token?")),
    h("p", { class: "hint" }, "Lokale KI kostet nichts. Bei Cloud-KI rechnet LearnBro mit Preisen, die du einträgst. Das sind Schätzungen, maßgeblich ist die Rechnung deines Anbieters."),
    h("div", { class: "row" }, h("label", { for: "usage-period" }, "Zeitraum: "), period, thresholdField(draw)), out);
}

// Breite per CSSOM setzen: Die CSP der App (style-src 'self') verbietet style-Attribute.
function bar(pct, label) {
  const el = h("span", { class: "bar", role: "img", "aria-label": label });
  el.style.setProperty("--w", `${pct}%`);
  return el;
}

function thresholdField(draw) {
  const input = h("input", { type: "number", min: "0", step: "any", id: "usage-threshold", class: "num-in", "aria-label": "Warnschwelle für Kosten", placeholder: "keine", value: localStorage.getItem(THRESHOLD_KEY) || "" });
  input.addEventListener("change", () => { if (Number(input.value) > 0) localStorage.setItem(THRESHOLD_KEY, input.value); else localStorage.removeItem(THRESHOLD_KEY); toast("Warnschwelle gespeichert."); draw(); });
  return h("span", { class: "row" }, h("label", { for: "usage-threshold" }, "Warnen ab Kosten (optional): "), input);
}

function aboutTab(st) {
  return h("section", { class: "card" }, h("h2", {}, "Über LearnBro"),
    h("p", {}, "LearnBro holt dein Schulmaterial, erzeugt daraus Lernzettel, Karten und Übungen und merkt sich, was du schon kannst."),
    h("p", { class: "hint" }, "Alle Daten liegen auf deinem Rechner:"), h("p", {}, h("code", {}, st.data_dir)));
}

// ---------- Fächer und Datenschutz ----------

function privacyTab(st) {
  return h("section", { class: "card" }, h("h2", {}, "Datenschutz je Fach"),
    h("p", { class: "hint" }, "Lokale KI", help("lokal", "Was heißt lokal?"), " darf immer alles lesen. Eine Cloud-KI", help("cloud", "Was ist Cloud-KI?"), " bekommt nur Textausschnitte aus Fächern, die du hier erlaubst."),
    st.subjects.length === 0 ? h("p", { class: "hint" }, "Noch kein Fach angelegt. Importiere zuerst Material.") :
      h("table", { class: "privacy" }, h("thead", {}, h("tr", {}, h("th", { scope: "col" }, "Fach"), h("th", { scope: "col" }, "Cloud-KI erlaubt"), h("th", { scope: "col" }, "Was dann übertragen wird"))),
        h("tbody", {}, st.subjects.map((s) => {
          const what = h("td", { class: "hint" });
          const set = (on) => what.replaceChildren(on ? "Textausschnitte (Abschnitte) aus dem Material dieses Fachs und deine Fragen gehen an den Cloud-Anbieter." : "Nichts. Nur die lokale KI liest dieses Fach.");
          set(s.cloud_allowed);
          return h("tr", {}, h("th", { scope: "row" }, s.name), h("td", {}, h("label", { class: "switch" },
            h("input", { type: "checkbox", role: "switch", "aria-label": `${s.name}: Cloud-KI erlauben`, checked: s.cloud_allowed, onchange: async (e) => {
              try { await call("ai_set_cloud", { subjectId: s.id, allowed: e.target.checked }); set(e.target.checked); toast(e.target.checked ? "Cloud-KI erlaubt." : "Nur noch lokal."); }
              catch (err) { e.target.checked = !e.target.checked; toast(friendly(err)); }
            } }), h("span", { class: "slider", "aria-hidden": "true" }))), what);
        }))));
}

// ---------- Lernen ----------

function lernenTab() {
  return h("section", { class: "card" }, h("h2", {}, "Lernen"),
    h("p", { class: "hint" }, "Ein kleines Ziel hilft, dranzubleiben. Kurz und regelmäßig schlägt lang und selten."),
    goalRow(), planGoalRow(), streakRow(),
    h("p", { class: "hint" }, "Wann eine Karte wiederkommt, bestimmt das Verfahren SM-2.", help("sm2", "Was ist SM-2?")));
}

// ---------- Daten und Konten ----------

async function datenTab(st, nav, reload) {
  const rows = h("ul", { class: "plain" });
  const row = (name, state, action) => h("li", { class: "row" }, h("b", {}, name), h("span", { class: "hint" }, state), action);
  let moodle = null, claudeKey = false, oa = null;
  try { moodle = await call("moodle_status"); } catch { /* unbekannt */ }
  try { claudeKey = await call("claude_has_key"); } catch { /* unbekannt */ }
  try { oa = await call("openai_info"); } catch { /* unbekannt */ }
  rows.append(
    row("Moodle", moodle?.logged_in ? `angemeldet als ${moodle.username} bei ${moodle.base_url}` : "nicht angemeldet",
      moodle?.logged_in ? h("button", { class: "link", onclick: async () => { try { await call("moodle_logout"); toast("Abgemeldet."); reload(); } catch (e) { toast(friendly(e)); } } }, "Abmelden")
        : h("button", { class: "link", onclick: () => nav?.go("material") }, "Im Bereich „Material“ anmelden")),
    row("Claude API-Key", claudeKey ? "gespeichert" : "kein Key", claudeKey && h("button", { class: "link", onclick: async () => { try { await call("claude_forget"); toast("Key gelöscht."); reload(); } catch (e) { toast(friendly(e)); } } }, "Löschen")),
    row("OpenAI-kompatibler API-Key", oa?.has_key ? "gespeichert" : "kein Key", oa?.has_key && h("button", { class: "link", onclick: async () => { try { await call("openai_forget"); toast("Key gelöscht."); reload(); } catch (e) { toast(friendly(e)); } } }, "Löschen")));
  return h("div", {},
    h("section", { class: "card" }, h("h2", {}, "Zugangsdaten"),
      h("p", { class: "hint" }, "Zugangsdaten (Moodle, ", "API-Keys", help("apikey", "Was ist ein API-Key?"), ") liegen im Schlüsselbund des Systems, nie in dieser Datenbank. Hier kannst du sie einzeln löschen."), rows),
    h("section", { class: "card" }, h("h2", {}, "Deine Daten"),
      h("p", {}, "Alles liegt in diesem Ordner auf deinem Rechner:"), h("p", {}, h("code", {}, st.data_dir)),
      h("p", { class: "hint" }, "Material, Karten, Lernzettel und Lernstand sind darin gespeichert. Eine Kopie des Ordners ist eine vollständige Sicherung.")));
}

function goalRow() {
  const input = h("input", { type: "number", min: "0", max: "500", id: "goal", "aria-label": "Karten pro Tag", class: "num-in" });
  call("settings_get_goal").then((g) => { input.value = g; }).catch(() => {});
  const save = async () => {
    try { const g = await call("settings_set_goal", { goal: Number(input.value) }); input.value = g; toast(g ? `Tagesziel: ${g} Karten.` : "Kein Tagesziel."); }
    catch (e) { toast(friendly(e)); }
  };
  const mark = h("span", { class: "dirty", id: "goal-state", role: "status", "aria-live": "polite" });
  let saved = null;
  call("settings_get_goal").then((g) => { saved = String(g); }).catch(() => {});
  input.addEventListener("input", () => { mark.className = "dirty"; mark.textContent = saved !== null && input.value !== saved ? "● Nicht gespeichert" : ""; });
  const doSave = async () => { await save(); saved = input.value; mark.className = "dirty saved"; mark.textContent = "✓ Gespeichert"; };
  input.addEventListener("change", doSave);
  return h("div", { class: "row" }, h("label", { for: "goal" }, "Tagesziel in Karten (0 = keins): "), input, h("button", { onclick: doSave }, "Speichern"), mark);
}

function planGoalRow() {
  const box = h("input", { type: "checkbox", id: "goal-from-plan", checked: true });
  call("settings_get_goal_from_plan").then((v) => { box.checked = v; }).catch(() => {});
  box.addEventListener("change", async () => {
    try { await call("settings_set_goal_from_plan", { on: box.checked }); toast(box.checked ? "Der Lernplan erhöht das Tagesziel." : "Das Tagesziel bleibt, wie du es eingestellt hast."); }
    catch (e) { box.checked = !box.checked; toast(friendly(e)); }
  });
  return h("label", { class: "check" }, box, " Tagesziel an den Lernplan anpassen: je Thema, das heute im Plan der nächsten Arbeit steht, kommen 5 Karten dazu.");
}

function streakRow() {
  const box = h("input", { type: "checkbox", id: "show-streak", checked: true });
  call("settings_get_streak").then((v) => { box.checked = v; }).catch(() => {});
  box.addEventListener("change", async () => {
    try { await call("settings_set_streak", { show: box.checked }); toast(box.checked ? "Lernserie wird angezeigt." : "Lernserie ist ausgeblendet."); }
    catch (e) { box.checked = !box.checked; toast(friendly(e)); }
  });
  return h("label", { class: "check" }, box, " Lernserie (Tage in Folge) auf „Heute“ anzeigen. Wer keinen Druck mag, schaltet sie ab.");
}
