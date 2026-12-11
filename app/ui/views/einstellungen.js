import { call, friendly } from "../api.js";
import { h, toast } from "../dom.js";
import { fmtElapsed, progress } from "../progress.js";
import { claudeCodePanel, openaiPanel } from "../ki-panels.js";

export async function render(root, nav) {
  root.replaceChildren(h("h1", {}, "Einstellungen"),
    h("p", { class: "lead" }, "KI wählen, Datenschutz festlegen, Datenordner finden."));
  let st;
  try { st = await call("ai_status"); } catch (e) { root.append(h("p", { class: "error", role: "alert" }, friendly(e))); return; }

  const reload = () => { nav?.refreshAi(); return render(root, nav); };
  const result = h("div", { class: "hint", "aria-live": "polite" });

  const radios = st.providers.map((p) =>
    h("label", { class: "choice" },
      h("input", { type: "radio", name: "prov", value: p.id, checked: p.active, onchange: async () => {
        try { await call("ai_set_provider", { id: p.id }); await reload(); } catch (e) { toast(friendly(e)); }
      } }), " ", p.label));

  const statusLine = st.ready
    ? h("p", { class: "ok" }, `✓ Bereit: ${st.model}. `, st.local ? "Alles bleibt auf deinem Rechner." : "Textausschnitte aus erlaubten Fächern gehen an diesen Anbieter.")
    : h("p", { class: "warn" }, `Noch nicht eingerichtet: ${st.problem}`);

  const test = h("button", { disabled: !st.ready, onclick: async () => {
    test.disabled = true;
    const p = progress({ title: "Teste die KI …", note: "Bei lokalen Modellen kann der erste Start etwas dauern (Modell wird geladen)." });
    result.replaceChildren(p.el);
    try { const a = await call("ai_test"); result.replaceChildren(`Antwort: ${a} (${fmtElapsed(p.stop())})`); }
    catch (e) { p.stop(); result.replaceChildren(`Hat nicht geklappt: ${friendly(e)}`); }
    test.disabled = false;
  } }, "KI testen");

  const active = st.providers.find((p) => p.active)?.id;
  const setup = h("div", { class: "setup" });
  if (active === "ollama") ollamaPanel(setup, reload);
  else if (active === "claude") claudePanel(setup, reload);
  else if (active === "claude-code") claudeCodePanel(setup, reload);
  else if (active === "openai") openaiPanel(setup, reload);

  root.append(
    h("section", { class: "card" }, h("h2", {}, "Welche KI soll arbeiten?"),
      h("div", { class: "choices", role: "radiogroup", "aria-label": "KI-Anbieter" }, radios), statusLine,
      h("div", { class: "row" }, test), result, setup,
      !st.embedder_ready && h("p", { class: "hint warn" }, "Für „Fragen stellen“ fehlt noch ein Such-Modell (Embedding)."),
      h("details", {}, h("summary", {}, "Einrichtung im Terminal (optional)"),
        h("p", {}, "Wähle oben einen Anbieter, dann erscheint hier seine Einrichtung. Alternativ geht alles im Terminal:"),
        h("ul", {},
          h("li", {}, "Lokal (kostenlos, privat): ", h("code", {}, "learnbro ai setup ollama")),
          h("li", {}, "Claude über API-Key: ", h("code", {}, "learnbro ai setup claude")),
          h("li", {}, "Claude über dein Abo: ", h("code", {}, "learnbro ai setup claude-code")),
          h("li", {}, "OpenAI und kompatible: ", h("code", {}, "learnbro ai setup openai")),
          h("li", {}, "Bei Unsicherheit: ", h("code", {}, "learnbro ai hardware"), " empfiehlt ein Modell für deinen Rechner.")))),
    h("section", { class: "card" }, h("h2", {}, "Lernen"),
      h("p", { class: "hint" }, "Ein kleines Ziel hilft, dranzubleiben. Kurz und regelmäßig schlägt lang und selten."),
      goalRow()),
    h("section", { class: "card" }, h("h2", {}, "Datenschutz je Fach"),
      h("p", { class: "hint" }, "Lokale KI darf immer alles lesen. Eine Cloud-KI (z. B. Claude) bekommt nur Textausschnitte aus Fächern, die du hier erlaubst."),
      st.subjects.length === 0 ? h("p", { class: "hint" }, "Noch kein Fach angelegt.") :
        h("ul", { class: "plain" }, st.subjects.map((s) => h("li", {}, h("label", { class: "check" },
          h("input", { type: "checkbox", checked: s.cloud_allowed, onchange: async (e) => {
            try { await call("ai_set_cloud", { subjectId: s.id, allowed: e.target.checked }); toast(e.target.checked ? "Cloud-KI erlaubt." : "Nur noch lokal."); }
            catch (err) { e.target.checked = !e.target.checked; toast(friendly(err)); }
          } }), ` ${s.name}: Cloud-KI erlauben`))))),
    h("section", { class: "card" }, h("h2", {}, "Deine Daten"),
      h("p", {}, "Alles liegt in diesem Ordner auf deinem Rechner:"), h("p", {}, h("code", {}, st.data_dir)),
      h("p", { class: "hint" }, "Zugangsdaten (Moodle, API-Keys) liegen im Schlüsselbund des Systems, nie in dieser Datenbank.")));
}

const gb = (b) => `${(b / 1e9).toFixed(1)} GB`;

async function ollamaPanel(box, reload) {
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

async function claudePanel(box, reload) {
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

function goalRow() {
  const input = h("input", { type: "number", min: "0", max: "500", id: "goal", "aria-label": "Karten pro Tag", class: "num-in" });
  call("settings_get_goal").then((g) => { input.value = g; }).catch(() => {});
  const save = async () => {
    try { const g = await call("settings_set_goal", { goal: Number(input.value) }); input.value = g; toast(g ? `Tagesziel: ${g} Karten.` : "Kein Tagesziel."); }
    catch (e) { toast(friendly(e)); }
  };
  input.addEventListener("change", save);
  return h("div", { class: "row" }, h("label", { for: "goal" }, "Tagesziel in Karten (0 = keins): "), input, h("button", { onclick: save }, "Speichern"));
}
