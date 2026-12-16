import { call, friendly } from "../api.js";
import { fixSubject, h } from "../dom.js";
import { progress } from "../progress.js";
import { kiWahl } from "../ki-wahl.js";
import { errorBox } from "../errors.js";

export async function render(root, nav) {
  root.replaceChildren(h("h1", {}, "Fragen stellen"),
    h("p", { class: "lead" }, "Frag dein Material aus. Die KI sucht passende Stellen in deinen Unterlagen und antwortet mit Quellenangabe."));
  let subjects;
  try { subjects = (await call("list_subjects")); } catch (e) { root.append(err(e)); return; }
  if (subjects.length === 0) {
    root.append(h("div", { class: "card empty" }, h("h2", {}, "Noch kein Material"), h("p", {}, "Importiere zuerst Dateien, dann kannst du Fragen stellen."),
      h("button", { class: "primary", onclick: () => nav.go("material") }, "Material hinzufügen")));
    return;
  }
  const select = h("select", { "aria-label": "Fach" }, subjects.map((s) => h("option", { value: s.id }, s.name)));
  fixSubject(nav, select);
  const log = h("div", { class: "chatlog", "aria-live": "polite" });
  const input = h("textarea", { rows: "2", placeholder: "Deine Frage, z. B. „Was ist der Unterschied zwischen Lastenheft und Pflichtenheft?“", "aria-label": "Frage" });
  const send = h("button", { class: "primary" }, "Frage stellen");
  let history = [];
  let busy = false;

  const ai = kiWahl({ purpose: "chat", nav });
  let aiName = "";
  ai.onChange(() => refreshAi());
  const refreshAi = async () => { const r = await ai.refresh(select.value); aiName = r?.purpose?.ready ? r.purpose.model : ""; };
  select.addEventListener("change", () => { history = []; log.replaceChildren(); refreshAi(); });
  refreshAi();
  const main = h("div", { class: "chatmain" }, h("div", { class: "row" }, h("label", {}, "Fach: "), select), ai.el, log,
    h("div", { class: "composer" }, input, send),
    h("p", { class: "hint" }, "Enter sendet, Umschalt+Enter macht eine neue Zeile. Die KI kann sich irren: prüfe wichtige Antworten an der Quelle."));
  root.append(nav.subject ? h("div", { class: "chatgrid" }, main, studio(nav)) : main);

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
      const before = history.slice();
      const a = await call("chat_ask", { subjectId: select.value, question: q, history, ai: ai.value });
      history.push([true, q], [false, a.text]);
      p.stop(); wait.replaceWith(answer(a, { subjectId: select.value, question: q, history: before, ai: ai.value, nav }));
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

/** Studio-Leiste im Fach-Chat: alles, was sich aus dem Fach erzeugen lässt, ein Klick entfernt. */
function studio(nav) {
  const go = (tab) => () => nav.goSubject(nav.subject, tab);
  const row = (id, title, note, tab) => h("li", {}, h("div", {}, h("b", {}, title), h("small", {}, note)), h("button", { id, onclick: go(tab) }, "Öffnen"));
  return h("aside", { class: "studio", "aria-label": "Studio" }, h("h2", {}, "Studio"),
    h("ul", {},
      row("studio-arbeit", "Arbeit", "Probearbeit mit Zeit und Quellen", "ueben"),
      row("studio-lernzettel", "Lernzettel", "Zusammenfassung zum Lesen", "lernzettel"),
      row("studio-karten", "Karten", "Karten lernen oder neue erzeugen", "karten"),
      row("studio-quellen", "Quellen", "Material und Moodle", "material")));
}

function answer(a, ctx) {
  const second = h("div", { class: "second", "aria-live": "polite" });
  return h("div", { class: "msg bot" }, h("p", { class: "atext" }, a.text),
    a.uncited && h("p", { class: "hint warn" }, "Diese Antwort nennt keine Quelle. Bitte mit Vorsicht lesen."),
    a.sources.length > 0 && h("ul", { class: "sources" }, a.sources.map((s) =>
      h("li", {}, h("b", {}, `[${s.n}] `), s.title, s.pages && `, ${s.pages}`))),
    ctx && h("div", { class: "row" }, h("button", { class: "second-btn", onclick: (e) => secondOpinion(e.currentTarget, second, a, ctx) }, "Gegenprüfen mit der anderen KI")),
    second);
}

/** Zweite Meinung (#137): dieselbe Frage an die andere KI (lokal ↔ Cloud), beide Antworten nebeneinander. */
async function secondOpinion(btn, box, first, ctx) {
  btn.disabled = true;
  const p = progress({ title: "Die andere KI antwortet …", note: "Dieselbe Frage, dieselben Textstellen." });
  box.replaceChildren(p.el);
  try {
    const who = await call("ai_partner", { purpose: "chat", ai: ctx.ai });
    if (!who.partner) {
      p.stop();
      box.replaceChildren(h("p", { class: "hint warn", role: "status" }, who.first.local === false
        ? "Die lokale KI (Ollama) ist nicht eingerichtet. Richte sie in den Einstellungen ein, dann kannst du vergleichen."
        : "Es ist keine Cloud-KI eingerichtet (Claude oder OpenAI-kompatibel). Richte eine in den Einstellungen ein, dann kannst du vergleichen."));
      btn.disabled = false; return;
    }
    const other = await call("chat_ask", { subjectId: ctx.subjectId, question: ctx.question, history: ctx.history, ai: who.partner.provider_id });
    const cmp = await call("opinion_compare", { a: first.text, b: other.text });
    p.stop();
    const nameA = who.first.model ?? who.first.provider_label;
    const nameB = who.partner.model ?? who.partner.provider_label;
    const side = (name, local, segs, a) => h("section", { class: "card opinion-side" },
      h("h3", {}, name, " ", h("span", { class: "tag" }, local ? "Lokal" : "Cloud")),
      h("p", {}, segs.map((s) => h("span", { class: s.differs ? "differs" : "" }, s.text, " "))),
      a.uncited && h("p", { class: "hint warn" }, "Diese Antwort nennt keine Quelle."),
      a.sources.length > 0 && h("ul", { class: "sources" }, a.sources.map((x) => h("li", {}, h("b", {}, `[${x.n}] `), x.title, x.pages && `, ${x.pages}`))));
    const verdict = h("div", { class: "opinion-verdict", role: "group", "aria-label": "Welche Antwort war besser?" });
    const rate = async (better) => {
      verdict.querySelectorAll("button").forEach((b) => { b.disabled = true; });
      try {
        const hint = await call("opinion_feedback", { subjectId: ctx.subjectId, purpose: "chat", modelA: nameA, modelB: nameB, better });
        verdict.replaceChildren(h("p", { class: "hint", role: "status" }, "Danke, gemerkt."), hint && h("p", { class: "opinion-reco" }, hint, " (Das ist nur deine bisherige Erfahrung, keine Garantie.)"));
      } catch (e) { verdict.replaceChildren(h("p", { class: "error", role: "alert" }, friendly(e))); }
    };
    verdict.append(h("b", {}, "Welche war besser? "),
      h("button", { class: "vote-a", onclick: () => rate("a") }, "Die linke"),
      h("button", { class: "vote-same", onclick: () => rate("same") }, "Gleich gut"),
      h("button", { class: "vote-b", onclick: () => rate("b") }, "Die rechte"));
    box.replaceChildren(
      h("div", { class: "opinion" }, side(nameA, who.first.local !== false, cmp.a, first), side(nameB, who.partner.local !== false, cmp.b, other)),
      h("p", { class: "hint" }, "Markiert sind Sätze, die in der anderen Antwort nicht vorkommen."),
      who.partner.local === false && h("p", { class: "hint warn" }, "Für die zweite Meinung gingen Frage und passende Textstellen an die Cloud-KI."),
      verdict);
  } catch (e) { p.stop(); box.replaceChildren(errorBox(e, ctx.nav)); }
  btn.disabled = false;
}

function problem(e, nav) {
  return h("div", { class: "msg bot" }, errorBox(e, nav));
}

const err = (e) => h("p", { class: "error", role: "alert" }, friendly(e));
