// Einrichtungs-Panels für KI-Anbieter, die in den Einstellungen unter der Auswahl erscheinen.
import { call, friendly } from "./api.js";
import { h, toast } from "./dom.js";


const field = (label, control, help) => h("label", { class: "field" }, h("span", { class: "lbl" }, label), control, help && h("span", { class: "hint" }, help));

const EFFORT_LABEL = { low: "niedrig (schnell)", medium: "mittel", high: "hoch", xhigh: "sehr hoch", max: "maximal (langsam)" };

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
