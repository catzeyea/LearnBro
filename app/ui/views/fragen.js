import { call, friendly } from "../api.js";
import { h } from "../dom.js";
import { progress } from "../progress.js";
import { aiLine } from "../ai-info.js";

export async function render(root, nav) {
  root.replaceChildren(h("h1", {}, "Fragen stellen"),
    h("p", { class: "lead" }, "Frag dein Material aus. Die Antwort kommt nur aus deinen Unterlagen und nennt die Quelle."));
  let subjects;
  try { subjects = (await call("list_subjects")); } catch (e) { root.append(err(e)); return; }
  if (subjects.length === 0) {
    root.append(h("div", { class: "card empty" }, h("h2", {}, "Noch kein Material"), h("p", {}, "Importiere zuerst Dateien, dann kannst du Fragen stellen."),
      h("button", { class: "primary", onclick: () => nav.go("material") }, "Material hinzufügen")));
    return;
  }
  const select = h("select", { "aria-label": "Fach" }, subjects.map((s) => h("option", { value: s.id }, s.name)));
  const log = h("div", { class: "chatlog", "aria-live": "polite" });
  const input = h("textarea", { rows: "2", placeholder: "Deine Frage, z. B. „Was ist der Unterschied zwischen Lastenheft und Pflichtenheft?“", "aria-label": "Frage" });
  const send = h("button", { class: "primary" }, "Fragen");
  let history = [];
  let busy = false;

  const ai = aiLine("chat", nav);
  let aiName = "";
  const refreshAi = async () => { const r = await ai.refresh(select.value); aiName = r?.purpose?.ready ? r.purpose.model : ""; };
  select.addEventListener("change", () => { history = []; log.replaceChildren(); refreshAi(); });
  refreshAi();
  root.append(h("div", { class: "row" }, h("label", {}, "Fach: "), select), ai.el, log,
    h("div", { class: "composer" }, input, send),
    h("p", { class: "hint" }, "Enter sendet, Umschalt+Enter macht eine neue Zeile. Die KI kann sich irren: prüfe wichtige Antworten an der Quelle."));

  const ask = async () => {
    const q = input.value.trim();
    if (!q || busy) return;
    busy = true; send.disabled = true; input.value = "";
    log.append(h("div", { class: "msg me" }, q));
    const p = progress({ title: "Ich suche im Material und schreibe die Antwort …", note: "Die erste Frage dauert etwas länger, weil das Material erst durchsucht wird.", ai: aiName });
    const wait = h("div", { class: "msg bot wait" }, p.el);
    log.append(wait);
    wait.scrollIntoView?.({ block: "nearest" });
    try {
      const a = await call("chat_ask", { subjectId: select.value, question: q, history });
      history.push([true, q], [false, a.text]);
      p.stop(); wait.replaceWith(answer(a));
    } catch (e) {
      p.stop(); wait.replaceWith(problem(e, nav));
    }
    busy = false; send.disabled = false; input.focus();
    log.lastElementChild?.scrollIntoView?.({ block: "nearest" });
  };
  send.addEventListener("click", ask);
  input.addEventListener("keydown", (e) => { if (e.key === "Enter" && !e.shiftKey) { e.preventDefault(); ask(); } });
  input.focus();
}

function answer(a) {
  return h("div", { class: "msg bot" }, h("p", { class: "atext" }, a.text),
    a.uncited && h("p", { class: "hint warn" }, "Diese Antwort nennt keine Quelle. Bitte mit Vorsicht lesen."),
    a.sources.length > 0 && h("ul", { class: "sources" }, a.sources.map((s) =>
      h("li", {}, h("b", {}, `[${s.n}] `), s.title, s.pages && `, ${s.pages}`))));
}

function problem(e, nav) {
  const msg = friendly(e);
  const setup = /Embedding|Modell|Key|kein|Anbieter|Ollama|Verbindung|connect/i.test(msg);
  return h("div", { class: "msg bot" }, h("p", { class: "error", role: "alert" }, msg),
    setup && h("button", { onclick: () => nav.go("einstellungen") }, "KI-Einstellungen öffnen"));
}

const err = (e) => h("p", { class: "error", role: "alert" }, friendly(e));
