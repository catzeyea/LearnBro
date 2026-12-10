import { call, friendly } from "../api.js";
import { h, toast } from "../dom.js";

export async function render(root) {
  root.replaceChildren(h("h1", {}, "Einstellungen"),
    h("p", { class: "lead" }, "KI wählen, Datenschutz festlegen, Datenordner finden."));
  let st;
  try { st = await call("ai_status"); } catch (e) { root.append(h("p", { class: "error", role: "alert" }, friendly(e))); return; }

  const reload = () => render(root);
  const result = h("p", { class: "hint", "aria-live": "polite" });

  const radios = st.providers.map((p) =>
    h("label", { class: "choice" },
      h("input", { type: "radio", name: "prov", value: p.id, checked: p.active, onchange: async () => {
        try { await call("ai_set_provider", { id: p.id }); await reload(); } catch (e) { toast(friendly(e)); }
      } }), " ", p.label));

  const statusLine = st.ready
    ? h("p", { class: "ok" }, `✓ Bereit: ${st.model}. `, st.local ? "Alles bleibt auf deinem Rechner." : "Textausschnitte aus erlaubten Fächern gehen an diesen Anbieter.")
    : h("p", { class: "warn" }, `Noch nicht eingerichtet: ${st.problem}`);

  const test = h("button", { disabled: !st.ready, onclick: async () => {
    test.disabled = true; result.textContent = "Teste … (kann bei lokalen Modellen etwas dauern)";
    try { result.textContent = `Antwort: ${await call("ai_test")}`; }
    catch (e) { result.textContent = `Hat nicht geklappt: ${friendly(e)}`; }
    test.disabled = false;
  } }, "KI testen");

  root.append(
    h("section", { class: "card" }, h("h2", {}, "Welche KI soll arbeiten?"),
      h("div", { class: "choices", role: "radiogroup", "aria-label": "KI-Anbieter" }, radios), statusLine,
      h("div", { class: "row" }, test), result,
      !st.embedder_ready && h("p", { class: "hint warn" }, "Für „Fragen stellen“ fehlt noch ein Such-Modell (Embedding)."),
      h("details", {}, h("summary", {}, "Wie richte ich das ein?"),
        h("p", {}, "Die Einrichtung läuft aktuell noch im Terminal, die Oberfläche übernimmt danach:"),
        h("ul", {},
          h("li", {}, "Lokal (kostenlos, privat): ", h("code", {}, "learnbro ai setup ollama")),
          h("li", {}, "Claude über API-Key: ", h("code", {}, "learnbro ai setup claude")),
          h("li", {}, "Claude über dein Abo: ", h("code", {}, "learnbro ai setup claude-code")),
          h("li", {}, "Bei Unsicherheit: ", h("code", {}, "learnbro ai hardware"), " empfiehlt ein Modell für deinen Rechner.")))),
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
