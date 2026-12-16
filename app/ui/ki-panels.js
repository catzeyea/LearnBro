// Einrichtungs-Panels für KI-Anbieter, die in den Einstellungen unter der Auswahl erscheinen.
import { call, friendly } from "./api.js";
import { skeleton } from "./components/ui.js";
import { h, toast } from "./dom.js";


const field = (label, control, help) => h("label", { class: "field" }, h("span", { class: "lbl" }, label), control, help && h("span", { class: "hint" }, help));

const EFFORT_LABEL = { low: "niedrig (schnell)", medium: "mittel", high: "hoch", xhigh: "sehr hoch", max: "maximal (langsam)" };

const gb = (b) => `${(b / 1e9).toFixed(1)} GB`;

export async function ollamaPanel(box, reload) {
  box.replaceChildren(h("h3", {}, "Lokale KI einrichten"), h("p", { class: "hint" }, "Prüfe Rechner und Ollama …"));
  let i;
  try { i = await call("ollama_info"); } catch (e) { box.replaceChildren(h("p", { class: "error", role: "alert" }, friendly(e))); return; }
  const machine = [i.gpu ? `Grafikkarte: ${i.gpu}` : "keine Grafikkarte erkannt", i.vram_gb ? `${i.vram_gb.toFixed(0)} GB VRAM` : null, i.ram_gb ? `${i.ram_gb.toFixed(0)} GB Arbeitsspeicher` : null].filter(Boolean).join(" · ");
  const parts = [h("h3", {}, "Lokale KI einrichten"), h("p", { class: "hint" }, `Dein Rechner: ${machine}`), h("p", {}, i.recommendation_reason)];
  if (i.slow_warning) parts.push(h("p", { class: "warn" }, "Ohne passende Grafikkarte ist lokale KI langsam. Eine Cloud-KI kann sinnvoller sein."));
  if (!i.reachable) {
    parts.push(h("p", { class: "error" }, "Ollama läuft nicht oder ist nicht installiert."),
      h("p", { class: "hint" }, "Installiere es von ollama.com/download und starte es. Danach hier „Neu prüfen“."),
      h("button", { onclick: () => ollamaPanel(box, reload) }, "Neu prüfen"));
    box.replaceChildren(...parts); return;
  }
  const chat = i.models.filter((m) => !m.embedding);
  const emb = i.models.filter((m) => m.embedding);
  const pullRow = (model, label) => {
    const bar = h("progress", { max: "100", value: "0", hidden: true, "aria-label": "Fortschritt" });
    const msg = h("span", { class: "hint", "aria-live": "polite" });
    const btn = h("button", { onclick: async () => {
      btn.disabled = true; bar.hidden = false; msg.textContent = "Starte Download …";
      let un; try { un = await window.__TAURI__?.event?.listen("pull-progress", (e) => { msg.textContent = e.payload.status; if (e.payload.percent != null) bar.value = e.payload.percent; }); } catch { /* ohne Fortschritt */ }
      try { await call("ollama_pull", { model }); toast(`${model} geladen.`); un?.(); ollamaPanel(box, reload); }
      catch (e) { un?.(); msg.textContent = friendly(e); btn.disabled = false; }
    } }, label);
    return h("div", { class: "row" }, btn, bar, msg);
  };
  const installed = (n) => i.models.some((m) => m.name === n);
  if (i.recommended && !installed(i.recommended)) parts.push(pullRow(i.recommended, `Empfohlenes Modell laden: ${i.recommended}`), h("p", { class: "hint" }, "Der Download ist mehrere GB groß und kann dauern."));
  if (chat.length === 0) { box.replaceChildren(...parts, h("p", { class: "hint" }, "In Ollama ist noch kein Chat-Modell installiert.")); return; }
  const chatSel = h("select", { "aria-label": "Chat-Modell" }, chat.map((m) => h("option", { value: m.name }, `${m.name} (${gb(m.size_bytes)})`)));
  chatSel.value = i.chat_model && installed(i.chat_model) ? i.chat_model : (i.suggested_chat ?? chat[0].name);
  const embSel = h("select", { "aria-label": "Such-Modell" }, [h("option", { value: "" }, "(keins)"), ...emb.map((m) => h("option", { value: m.name }, m.name))]);
  embSel.value = i.embed_model && installed(i.embed_model) ? i.embed_model : (emb[0]?.name ?? "");
  const save = h("button", { class: "primary", onclick: async () => {
    try { await call("ollama_apply", { model: chatSel.value, embedModel: embSel.value || null }); toast("Gespeichert."); reload(); } catch (e) { toast(friendly(e)); }
  } }, "Übernehmen");
  parts.push(h("div", { class: "form" }, h("label", {}, "Modell zum Schreiben und Antworten", chatSel),
    h("label", {}, "Such-Modell für „Fragen stellen“ (Embedding)", embSel)),
    emb.length === 0 && [h("p", { class: "hint" }, "Für „Fragen stellen“ fehlt ein Such-Modell. Es ist klein und schnell geladen:"), pullRow("qwen3-embedding", "Such-Modell laden (qwen3-embedding)")],
    h("div", { class: "row end" }, save));
  box.replaceChildren(...parts);
}

export async function claudePanel(box, reload) {
  let has = false;
  try { has = await call("claude_has_key"); } catch { /* unbekannt */ }
  const key = h("input", { type: "password", id: "ckey", autocomplete: "off", placeholder: "sk-ant-…", "aria-label": "Claude-API-Key" });
  const msg = h("p", { "aria-live": "polite" });
  const go = h("button", { class: "primary" }, has ? "Neuen Key prüfen und speichern" : "Prüfen und speichern");
  go.addEventListener("click", async () => {
    go.disabled = true; msg.className = "hint"; msg.textContent = "Prüfe den Key bei Anthropic …";
    try { const name = await call("claude_connect", { key: key.value }); key.value = ""; toast(`Verbunden: ${name}`); reload(); }
    catch (e) { key.value = ""; msg.className = "error"; msg.textContent = friendly(e); go.disabled = false; }
  });
  box.replaceChildren(h("h3", {}, "Claude über API-Key"),
    h("p", { class: "hint" }, "Den Key erstellst du in der Anthropic Console. Er wird nur im Schlüsselbund deines Systems gespeichert, nie in einer Datei. Ein Claude.ai-Abo allein enthält keinen API-Zugang."),
    has && h("p", { class: "ok" }, "✓ Es ist ein Key gespeichert."),
    h("div", { class: "form" }, h("label", {}, "API-Key", key)),
    h("div", { class: "row end" }, has && h("button", { onclick: async () => { await call("claude_forget"); reload(); } }, "Key löschen"), go), msg,
    h("p", { class: "hint warn" }, "Wichtig: Material geht erst an Claude, wenn du es unten für das Fach erlaubst."));
}


/** Claude über das eigene Abo (Claude Code). */
export async function claudeCodePanel(box, reload) {
  box.replaceChildren(h("h3", {}, "Claude über dein Abo (Claude Code)"), h("p", { class: "hint" }, "Prüfe, ob Claude Code installiert und angemeldet ist …"));
  let i;
  try { i = await call("claude_code_info"); } catch (e) { box.replaceChildren(h("p", { class: "error", role: "alert" }, friendly(e))); return; }
  const recheck = h("button", { onclick: () => claudeCodePanel(box, reload) }, "Neu prüfen");
  const parts = [h("h3", {}, "Claude über dein Abo (Claude Code)"),
    h("p", { class: "hint" }, "LearnBro startet das auf deinem Rechner installierte Claude Code. Du meldest dich dort selbst mit deinem Claude-Abo an, LearnBro sieht deine Zugangsdaten nie. Jede Anfrage zählt gegen die Limits deines Abos. Ein Abo allein gibt keinen API-Zugang: ohne Claude Code brauchst du den API-Key (Anbieter „Claude (API-Key)“).")];
  if (!i.installed) {
    parts.push(h("p", { class: "error" }, "Claude Code wurde nicht gefunden."),
      h("ol", {},
        h("li", {}, "Installiere Claude Code, siehe die Anleitung ", h("code", {}, "code.claude.com/docs/en/quickstart"), "."),
        h("li", {}, "Öffne ein Terminal und starte ", h("code", {}, "claude"), ". Melde dich mit deinem Claude-Abo an."),
        h("li", {}, "Komm hierher zurück und klicke „Neu prüfen“.")),
      i.error && h("p", { class: "hint" }, `Technische Meldung: ${i.error}`), h("div", { class: "row" }, recheck));
    box.replaceChildren(...parts); return;
  }
  parts.push(h("p", { class: "ok" }, `✓ Gefunden: ${i.version}`));
  if (!i.logged_in) {
    parts.push(h("p", { class: "error" }, "Claude Code ist noch nicht angemeldet."),
      h("p", {}, "Öffne ein Terminal, starte ", h("code", {}, "claude"), " und melde dich mit deinem Claude-Abo an. Danach „Neu prüfen“."),
      h("div", { class: "row" }, recheck));
    box.replaceChildren(...parts); return;
  }
  parts.push(i.subscription
    ? h("p", { class: "ok" }, "✓ Angemeldet mit deinem Claude-Abo.")
    : h("p", { class: "warn" }, `Angemeldet über „${i.method ?? "unbekannt"}“, nicht über ein Abo. Abgerechnet wird dann darüber.`));
  const model = h("select", { id: "cc-model" }, h("option", { value: "" }, "Standard von Claude Code"),
    ...i.aliases.map(([v, l]) => h("option", { value: v }, `${v} – ${l}`)),
    i.model && !i.aliases.some(([v]) => v === i.model) && h("option", { value: i.model }, i.model));
  model.value = i.model ?? "";
  const effort = h("select", { id: "cc-effort" }, h("option", { value: "" }, "Standard von Claude Code"),
    ...i.efforts.map((e) => h("option", { value: e }, EFFORT_LABEL[e] ?? e)));
  effort.value = i.effort ?? "";
  const apply = h("button", { class: "primary", onclick: async () => {
    apply.disabled = true;
    try { await call("claude_code_apply", { model: model.value || null, effort: effort.value || null }); toast("Claude Code wird jetzt verwendet."); reload(); }
    catch (e) { toast(friendly(e)); apply.disabled = false; }
  } }, i.active ? "Speichern" : "Übernehmen und verwenden");
  parts.push(h("div", { class: "form grid" },
    field("Modell", model, "Aliase wie in der Claude-Code-Doku; sie zeigen auf die jeweils neueste Version."),
    field("Denktiefe", effort, "Höher = gründlicher, aber langsamer und mehr Verbrauch.")),
    h("div", { class: "row end" }, i.active && h("span", { class: "chip local" }, "wird verwendet"), recheck, apply),
    h("p", { class: "hint warn" }, "Wichtig: Material geht erst an Claude, wenn du es unten für das Fach erlaubst. Teste die Verbindung oben mit „KI testen“."));
  box.replaceChildren(...parts);
}

const PRESET_LABEL = { openai: "OpenAI", openrouter: "OpenRouter", omniroute: "OmniRoute (Gateway, viele Gratis-Angebote)", mistral: "Mistral", groq: "Groq", gemini: "Google Gemini", lmstudio: "LM Studio (lokal)", llamacpp: "llama.cpp (lokal)" };

/** OpenAI und andere OpenAI-kompatible Anbieter, auch lokale Server. */
export async function openaiPanel(box, reload) {
  box.replaceChildren(h("h3", {}, "OpenAI oder kompatibler Anbieter"), skeleton(1));
  let i;
  try { i = await call("openai_info"); } catch (e) { box.replaceChildren(h("p", { class: "error", role: "alert" }, friendly(e))); return; }
  const CUSTOM = "__custom";
  const preset = h("select", { id: "oa-preset" }, ...i.presets.map((p) => h("option", { value: p.name }, PRESET_LABEL[p.name] ?? p.name)), h("option", { value: CUSTOM }, "Eigene Adresse"));
  preset.value = i.preset ?? CUSTOM;
  const url = h("input", { type: "text", id: "oa-url", value: i.base_url, autocomplete: "off" });
  const key = h("input", { type: "password", id: "oa-key", autocomplete: "off", placeholder: "sk-…" });
  const jsonMode = h("select", { id: "oa-json" }, h("option", { value: "schema" }, "Schema (Standard)"), h("option", { value: "object" }, "Objekt (falls der Anbieter Schema ablehnt)"));
  jsonMode.value = i.json_mode;
  const hint = h("p", { class: "hint" });
  const msg = h("p", { "aria-live": "polite" });
  const models = h("div", {});
  const keyField = field("API-Key", key, null);
  const keyNote = h("span", { class: "hint" });
  const isLocal = () => { const p = i.presets.find((x) => x.name === preset.value); return p ? p.local : /^https?:\/\/(localhost|127\.|\[::1\])/i.test(url.value); };
  const sync = () => {
    const p = i.presets.find((x) => x.name === preset.value);
    if (p) url.value = p.base_url;
    url.readOnly = !!p;
    const local = isLocal();
    keyField.hidden = local;
    hint.textContent = local ? "Lokaler Server: kein Key nötig, die Daten bleiben auf deinem Rechner."
      : p?.name === "omniroute" ? "OmniRoute läuft auf deinem Rechner (zuerst installieren und starten: npm install -g omniroute, dann omniroute). Den Key legst du im OmniRoute-Dashboard unter „API Keys“ an. Achtung: OmniRoute leitet deine Anfragen an Cloud-Anbieter weiter, deshalb gilt es als Cloud-KI und das Fach muss freigegeben sein. Limits und Bedingungen der Gratis-Angebote legt jeder Anbieter selbst fest."
      : p ? `Key erstellen: ${p.hint}. Abgerechnet wird pro Anfrage über deinen Anbieter-Account.`
        : "Die Adresse muss mit https:// beginnen (nur lokale Server dürfen http:// nutzen) und auf /v1 o. ä. enden.";
    const samehost = (() => { try { return new URL(url.value).host === new URL(i.base_url).host; } catch { return false; } })();
    keyNote.textContent = !local && i.has_key && samehost ? "✓ Ein Key ist gespeichert. Leer lassen, um ihn zu behalten." : "";
  };
  preset.addEventListener("change", sync); url.addEventListener("input", sync);
  const connect = h("button", { class: "primary", onclick: async () => {
    connect.disabled = true; msg.className = "hint"; msg.textContent = "Prüfe Adresse und Key und lade die Modelle …";
    try {
      const list = await call("openai_connect", { baseUrl: url.value, key: key.value || null, jsonObject: jsonMode.value === "object" });
      key.value = ""; msg.className = "ok"; msg.textContent = `✓ Verbunden, ${list.length} Modelle gefunden.`; showModels(list);
    } catch (e) { key.value = ""; msg.className = "error"; msg.textContent = friendly(e); }
    connect.disabled = false;
  } }, "Verbinden und Modelle laden");
  function showModels(list) {
    const filter = h("input", { type: "text", id: "oa-filter", placeholder: "Modelle filtern, z. B. gpt", "aria-label": "Modelle filtern" });
    const sel = h("select", { id: "oa-model", size: String(Math.min(8, Math.max(3, list.length))) });
    const draw = () => { const q = filter.value.toLowerCase(); sel.replaceChildren(...list.filter((m) => m.toLowerCase().includes(q)).map((m) => h("option", { value: m, selected: m === i.model }, m))); };
    filter.addEventListener("input", draw); draw();
    const go = h("button", { class: "primary", onclick: async () => {
      if (!sel.value) { msg.className = "error"; msg.textContent = "Bitte ein Modell auswählen."; return; }
      go.disabled = true;
      try { await call("openai_apply", { model: sel.value }); toast("Dieser Anbieter wird jetzt verwendet."); reload(); } catch (e) { msg.className = "error"; msg.textContent = friendly(e); go.disabled = false; }
    } }, "Übernehmen und verwenden");
    models.replaceChildren(h("div", { class: "form" }, field("Modell", h("div", {}, filter, sel), "Welche Modelle es gibt und was sie kosten, steht beim Anbieter. LearnBro schlägt keins vor.")), h("div", { class: "row end" }, go));
  }
  box.replaceChildren(h("h3", {}, "OpenAI oder kompatibler Anbieter"),
    h("p", { class: "hint" }, "Für alle Anbieter mit OpenAI-kompatibler Schnittstelle: OpenAI selbst, OpenRouter, Mistral, Groq, Gemini oder ein lokaler Server wie LM Studio. Eine Alternative, wenn dein Rechner für lokale KI zu schwach ist."),
    i.active && i.model && h("p", { class: "ok" }, `✓ Wird verwendet: ${i.model}`),
    h("div", { class: "form grid" }, field("Anbieter", preset), field("Adresse (API)", url), keyField),
    keyNote, hint,
    h("details", { class: "more" }, h("summary", {}, "Erweitert"), h("div", { class: "form" }, field("Strukturierte Ausgabe", jsonMode, "LearnBro braucht JSON-Antworten. Wenn der Anbieter Schema-Antworten ablehnt, hilft „Objekt“."))),
    h("div", { class: "row end" }, i.has_key && h("button", { class: "link", onclick: async () => { await call("openai_forget"); toast("Key gelöscht."); reload(); } }, "Gespeicherten Key löschen"), connect), msg, models,
    h("p", { class: "hint warn" }, "Bei Cloud-Anbietern geht Material erst an den Anbieter, wenn du es unten für das Fach erlaubst. Der Key liegt nur im Schlüsselbund deines Systems und geht nur an die hier eingetragene Adresse."));
  sync();
  if (i.model) models.replaceChildren(h("p", { class: "hint" }, `Aktuelles Modell: ${i.model}. `,
    h("button", { type: "button", class: "link", id: "oa-refresh", onclick: () => connect.click() }, "Modellliste vom Anbieter neu laden"), " (nutzt den gespeicherten Key)."));
}
