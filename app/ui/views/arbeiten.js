// Arbeiten: Klassenarbeit, Test, Klausur, Zwischen- und Abschlussprüfung vorbereiten. Nach Datum sortiert, mit Countdown.
import { call, friendly, tzOffsetSecs } from "../api.js";
import { errorBox } from "../errors.js";
import { h, toast } from "../dom.js";
import { panel } from "../erzeugen.js";
import { kiWahl } from "../ki-wahl.js";
import { listen, progress } from "../progress.js";
import { aiTag } from "../ai-info.js";

const KINDS = [["klassenarbeit", "Klassenarbeit"], ["test", "Test"], ["klausur", "Klausur"], ["zwischenpruefung", "Zwischenprüfung"], ["abschlusspruefung", "Abschlussprüfung"]];

export const countdown = (d) => (d == null ? "ohne Datum" : d === 0 ? "heute" : d === 1 ? "morgen" : d > 1 ? `in ${d} Tagen` : d === -1 ? "gestern" : `vor ${-d} Tagen`);
const fmtDate = (iso) => (iso ? new Date(`${iso}T12:00:00`).toLocaleDateString("de-DE", { weekday: "short", day: "2-digit", month: "2-digit", year: "numeric" }) : "");

export async function render(root, nav) {
  root.replaceChildren(h("h1", {}, "Arbeiten"),
    h("p", { class: "lead" }, "Bereite jede Art von Arbeit vor: Klassenarbeit, Test, Klausur, Zwischen- oder Abschlussprüfung. Trage Datum und Themen ein, den Rest erledigst du Schritt für Schritt."));
  let subjects, list;
  try { subjects = await call("list_subjects"); } catch (e) { root.append(errorBox(e, nav)); return; }
  const filter = h("select", { id: "af", "aria-label": "Fach filtern" }, h("option", { value: "" }, "Alle Fächer"), subjects.map((s) => h("option", { value: s.id }, s.name)));
  const box = h("div", { id: "alist" });
  const formBox = h("div", {});
  const bar = h("div", { class: "row" }, h("label", {}, "Fach: "), filter,
    h("button", { class: "primary", id: "anew", onclick: () => edit(null) }, "Neue Arbeit"),
    h("button", { onclick: () => nav.go("pruefung") }, "Prüfung üben"));
  root.append(bar, formBox, box);
  filter.addEventListener("change", load);

  async function load() {
    try { list = await call("assessment_list", { subjectId: filter.value || null, tzOffsetSecs: tzOffsetSecs() }); }
    catch (e) { box.replaceChildren(errorBox(e, nav)); return; }
    if (list.length === 0) {
      box.replaceChildren(h("div", { class: "card empty" }, h("h2", {}, "Noch keine Arbeit"),
        h("p", {}, subjects.length === 0 ? "Lege zuerst ein Fach an oder importiere Material, dann kannst du hier eine Arbeit vorbereiten." : "Lege eine Arbeit mit Datum und Themen an. Du siehst dann, wie viele Tage noch bleiben, und kannst gezielt dafür lernen."),
        subjects.length > 0 && h("button", { class: "primary", onclick: () => edit(null) }, "Erste Arbeit anlegen")));
      return;
    }
    box.replaceChildren(h("ul", { class: "sheetlist" }, list.map((a) => h("li", { class: "card arbeit", "data-id": a.id },
      h("div", { class: "row" }, h("h2", {}, a.title), h("span", { class: `tag ${a.days_left != null && a.days_left <= 7 && a.days_left >= 0 ? "warn" : "muted"}` }, countdown(a.days_left))),
      h("p", { class: "hint" }, `${a.kind_label} · ${a.subject}${a.due_date ? ` · ${fmtDate(a.due_date)}` : ""} · ${a.status}`),
      a.topics.length > 0 && h("div", { class: "row", role: "group", "aria-label": "Themen abhaken" }, a.topics.map((t) => h("label", { class: "chip check" },
        h("input", { type: "checkbox", checked: a.done_topics.some((d) => d.toLowerCase() === t.toLowerCase()), "aria-label": `${t} erledigt`,
          onchange: async (e) => { try { await call("assessment_topic_done", { id: a.id, topic: t, done: e.target.checked }); toast(e.target.checked ? "Abgehakt." : "Wieder offen."); load(); } catch (err) { e.target.checked = !e.target.checked; toast(friendly(err)); } } }), ` ${t}`))),
      a.topics.length > 0 && h("p", { class: "hint" }, `${a.done_topics.length} von ${a.topics.length} Themen erledigt`),
      a.notes && h("p", { class: "hint" }, a.notes),
      a.probes.length > 0 && h("ul", { class: "probes", "aria-label": "Probearbeiten" }, a.probes.map((p) => h("li", {},
        `${p.title}${p.minutes ? ` · ${p.minutes} Min.` : ""} `, h("button", { class: "link play", onclick: () => nav.go("pruefung", { subjectId: a.subject_id, examId: p.id }) }, "Durchspielen")))),
      a.materials.length > 0 && h("p", { class: "hint", "data-materials": "" }, `Material: ${a.materials.join(", ")}`),
      a.grade && h("p", { class: "hint", "data-grade": "" }, `Ergebnis: ${a.grade}${a.result_notes ? ` · ${a.result_notes}` : ""}`),
      h("div", { class: "row" }, h("button", { onclick: () => edit(a) }, "Bearbeiten"),
        h("button", { class: "photo-btn", onclick: () => photo(a) }, "Foto hinzufügen"),
        h("button", { class: "spots-btn", onclick: () => spots(a) }, "Das solltest du lernen"),
        h("button", { class: "plan-btn", onclick: () => togglePlan(a) }, "Lernplan"),
        h("button", { class: "gen-btn", onclick: () => generate(a) }, "Dazu erzeugen"),
        h("button", { class: "res-btn", onclick: () => result(a) }, "Ergebnis eintragen"),
        h("button", { class: "link", onclick: () => ask(a) }, "Löschen")),
      a.topics.length > 0 && h("section", { class: "lights", "aria-label": "Fortschritt je Thema" }),
      h("div", { class: "arbeit-extra" })))));
    list.forEach((a) => lights(a));
  }

  // Fortschritts-Ampel je Thema (#141): Symbol und Text, nicht nur Farbe; Klick zeigt die Erklärung.
  const SYMBOL = { green: "✓", yellow: "▲", red: "✖", gray: "○" };
  async function lights(a) {
    const host = box.querySelector(`[data-id="${a.id}"] .lights`);
    if (!host) return;
    let r;
    try { r = await call("assessment_lights", { id: a.id }); } catch { return; }
    host.replaceChildren(h("h3", {}, "Fortschritt je Thema ", h("small", { class: "hint" }, "(Schätzung)")),
      h("ul", { class: "lightlist" }, r.map((l) => {
        const why = h("p", { class: "hint light-why", hidden: true }, l.explanation);
        const btn = h("button", { type: "button", class: `light ${l.light}`, "data-topic": l.topic, "aria-expanded": "false",
          onclick: () => { why.hidden = !why.hidden; btn.setAttribute("aria-expanded", String(!why.hidden)); } },
          h("span", { "aria-hidden": "true" }, SYMBOL[l.light]), ` ${l.topic}: ${l.label}`);
        return h("li", {}, btn, " ", h("button", { class: "link practice", onclick: () => generate(a, l.topic) }, "Dazu üben"), why);
      })));
  }

  const extra = (a) => box.querySelector(`[data-id="${a.id}"] .arbeit-extra`);

  // Foto einer Mitschrift: erst erkennen, Text prüfen und korrigieren, dann als Material der Arbeit speichern (#143).
  async function photo(a) {
    const host = extra(a);
    host.dataset.view = "photo";
    let path;
    try { path = await call("pick_path", { folder: false }); } catch (e) { toast(friendly(e)); return; }
    if (!path) return;
    host.replaceChildren(h("p", { class: "hint", role: "status" }, "Text wird erkannt …"));
    let r;
    try { r = await call("photo_recognize", { path }); } catch (e) { host.replaceChildren(errorBox(e, nav)); return; }
    const title = h("input", { type: "text", id: "p-title", value: path.split(/[\\/]/).pop().replace(/\.[^.]+$/, "") });
    const text = h("textarea", { id: "p-text", rows: "10" });
    text.value = r.text;
    host.replaceChildren(h("section", { class: "card", "aria-label": "Foto prüfen" }, h("h3", {}, "Erkannten Text prüfen"),
      r.warning && h("p", { class: "error", role: "alert", id: "p-warn" }, r.warning),
      h("p", { class: "hint" }, "Korrigiere Fehler der Texterkennung, bevor der Text als Material gespeichert wird."),
      h("div", { class: "form" }, h("label", {}, "Titel", title), h("label", {}, "Text", text)),
      h("div", { class: "row end" }, h("button", { onclick: () => host.replaceChildren() }, "Abbrechen"),
        h("button", { class: "primary", id: "p-save", onclick: async () => {
          try { await call("photo_save", { id: a.id, title: title.value, text: text.value }); toast("Als Material gespeichert."); load(); } catch (e) { toast(friendly(e)); }
        } }, "Als Material speichern"))));
    text.focus();
  }

  // KI-Themensuche: die besten Lernstellen im Material, priorisiert und mit Quellen (#129).
  async function spots(a) {
    const host = extra(a);
    if (host.dataset.view === "spots") { host.replaceChildren(); host.dataset.view = ""; return; }
    host.dataset.view = "spots";
    const list = h("div", { class: "spotlist", "aria-live": "polite" });
    const out = h("div", {});
    const wahl = kiWahl({ purpose: "task", nav });
    const go = h("button", { class: "primary spot-go" }, "Lernstellen suchen");
    const run = async (topic) => {
      go.disabled = true;
      const p = progress({ title: topic ? `Suche zu „${topic}“ …` : "Lernstellen werden gesucht …", ai: "",
        steps: [["draft", "Passende Stellen bewerten"], ["critique", "Gegen die Quellen prüfen"], ["revise", "Überarbeiten"]],
        note: "Das dauert je nach KI ein paar Minuten. Du kannst das Fenster offen lassen." });
      out.replaceChildren(p.el);
      const unlisten = await listen("gen-step", (k) => p.step(k));
      try {
        const made = await call("topic_search", { id: a.id, topic: topic ?? null, ai: wahl.value ?? null });
        p.stop();
        out.replaceChildren(h("p", { class: "hint", role: "status" }, `${made.recommendations} Empfehlungen gespeichert (KI: ${made.model}).${made.dropped.length ? ` ${made.dropped.length} ohne Quelle verworfen.` : ""}`));
        await show();
      } catch (e) { p.stop(); out.replaceChildren(errorBox(e, nav)); }
      unlisten();
      go.disabled = false;
    };
    go.addEventListener("click", () => run(null));
    async function show() {
      let r;
      try { r = await call("topic_hits", { id: a.id }); } catch (e) { list.replaceChildren(errorBox(e, nav)); return; }
      if (r.hits.length === 0 && r.gaps.length === 0) { list.replaceChildren(h("p", { class: "hint" }, a.topics.length ? "Noch keine Suche. Die KI sucht zu jedem Thema die besten Stellen in deinem Material." : "Trage zuerst Themen ein.")); return; }
      list.replaceChildren(...["must", "should", "could"].map((pr) => {
        const rows = r.hits.filter((x) => x.priority === pr);
        return rows.length > 0 && h("section", { class: `spotgroup ${pr}` }, h("h3", {}, rows[0].priority_label),
          h("ul", { class: "sheetlist" }, rows.map((x) => h("li", { class: "spot", "data-id": x.id },
            h("label", { class: "check" }, h("input", { type: "checkbox", checked: x.done, "aria-label": `${x.topic} gelernt`,
              onchange: async (e) => { try { await call("topic_hit_done", { hitId: x.id, done: e.target.checked }); } catch (err) { e.target.checked = !e.target.checked; toast(friendly(err)); } } }), h("b", {}, ` ${x.topic}`)),
            h("p", {}, x.reason),
            h("p", { class: "hint" }, `Quelle: ${x.sources.join("; ")} · `, aiTag(x.model, x.model_kind)),
            h("button", { class: "link more", onclick: () => run(x.topic) }, "Mehr dazu suchen")))));
      }), r.gaps.length > 0 && h("section", { class: "spotgroup gaps" }, h("h3", {}, "Dazu fehlt Material"),
        h("ul", {}, r.gaps.map((g) => h("li", {}, h("b", {}, g.topic), `: ${g.hint}`)))));
    }
    host.replaceChildren(h("section", { class: "card", "aria-label": "Das solltest du lernen" }, h("h3", {}, "Das solltest du lernen"),
      h("p", { class: "hint" }, "Die KI sucht zu deinen Themen und Hinweisen die besten Stellen im Material. Jede Empfehlung nennt ihre Quelle."),
      wahl.el, h("div", { class: "row" }, go), out, list));
    wahl.refresh(a.subject_id);
    await show();
  }

  // Lernplan bis zum Datum: wird bei jedem Öffnen neu berechnet, Tage ohne Lernen verschieben den Rest von selbst.
  async function togglePlan(a) {
    const host = extra(a);
    if (host.dataset.view === "plan") { host.replaceChildren(); host.dataset.view = ""; return; }
    host.dataset.view = "plan";
    if (!a.due_date) { host.replaceChildren(h("p", { class: "hint" }, "Trage ein Datum ein, dann entsteht hier ein Lernplan.")); return; }
    let p;
    try { p = await call("assessment_plan", { id: a.id, tzOffsetSecs: tzOffsetSecs() }); } catch (e) { host.replaceChildren(h("p", { class: "error", role: "alert" }, friendly(e))); return; }
    const notes = [];
    if (p.open_topics === 0) notes.push("Alle Themen sind abgehakt.");
    else if (p.no_time) notes.push(`Es bleibt kein Lerntag mehr. ${p.open_topics} Themen sind offen, wiederhole heute am besten die schwächsten.`);
    if (p.tight) notes.push("Das Pensum pro Tag ist hoch. Früher anfangen oder Themen streichen hilft.");
    host.replaceChildren(h("section", { class: "plan", "aria-label": "Lernplan" }, h("h3", {}, "Lernplan"),
      ...notes.map((n) => h("p", { class: "hint" }, n)),
      h("ol", { class: "planlist" }, p.days.map((d) => h("li", { class: d.offset === 0 ? "today" : "" },
        h("strong", {}, d.offset === 0 ? "Heute" : fmtDate(d.date)), ": ",
        d.entries.map((e) => (e.phase === "review" ? `${e.topic} (wiederholen)` : e.topic)).join(", ")))),
      h("p", { class: "hint" }, "Schätzung: schwache Themen kommen zuerst, die letzten Tage sind zum Wiederholen. Der Plan wird bei jedem Öffnen neu berechnet.")));
  }

  // Karten oder Lernzettel zu einem Thema der Arbeit erzeugen, Thema ist vorbelegt.
  function generate(a, chosen = null) {
    const host = extra(a);
    host.dataset.view = "gen";
    const topic = chosen ?? ((a.topics.find((t) => !a.done_topics.includes(t)) ?? a.topics[0]) ?? "");
    host.replaceChildren(h("section", { class: "card", "aria-label": "Dazu erzeugen" }, h("h3", {}, "Dazu erzeugen"),
      h("p", { class: "hint" }, "Wähle, was zu den Themen entstehen soll."),
      h("div", { class: "row" },
        h("button", { class: "gen-sheet", onclick: () => open("sheet") }, "Lernzettel"),
        h("button", { class: "gen-cards", onclick: () => open("cards") }, "Karten"),
        h("button", { class: "gen-tasks", onclick: () => nav.go("pruefung") }, "Übungen"),
        h("button", { class: "gen-probe", onclick: () => probe(a) }, "Probearbeit")),
      h("div", { class: "gen-slot" })));
    function open(kind) {
      host.querySelector(".gen-slot").replaceChildren(panel({ kind, subjects, subjectId: a.subject_id, presetTopic: topic, nav, onDone: () => load() }));
    }
  }

  // Probearbeit aus den Themen: Aufgabenmix, Schwierigkeit, Zeit und Punkte einstellbar (#140).
  function probe(a) {
    const slot = extra(a).querySelector(".gen-slot");
    const TYPES = [["mc", "Multiple Choice"], ["free", "Freitext"], ["calc", "Rechnen"], ["case", "Fallaufgabe"]];
    const count = h("input", { type: "number", id: "pr-count", min: "1", max: "15", value: "8", class: "num-in" });
    const diff = h("select", { id: "pr-diff" }, [["easy", "Leicht"], ["medium", "Mittel"], ["hard", "Schwer"]].map(([v, l]) => h("option", { value: v, selected: v === "medium" }, l)));
    const minutes = h("input", { type: "number", id: "pr-min", min: "0", max: "600", value: "45", class: "num-in" });
    const points = h("input", { type: "number", id: "pr-points", min: "1", placeholder: "Standard", class: "num-in" });
    const types = h("div", { class: "row", role: "group", "aria-label": "Aufgabentypen" }, TYPES.map(([v, l]) => h("label", { class: "check" }, h("input", { type: "checkbox", value: v, checked: true }), ` ${l}`)));
    const wahl = kiWahl({ purpose: "task", nav });
    const go = h("button", { class: "primary", id: "pr-go" }, "Probearbeit erzeugen");
    const out = h("div", { "aria-live": "polite" });
    const field = (label, c, hint) => h("label", { class: "field" }, h("span", { class: "lbl" }, label), c, hint && h("span", { class: "hint" }, hint));
    go.addEventListener("click", async () => {
      const chosen = [...types.querySelectorAll("input:checked")].map((i) => i.value);
      if (chosen.length === 0) { out.replaceChildren(h("p", { class: "error", role: "alert" }, "Wähle mindestens einen Aufgabentyp.")); return; }
      go.disabled = true;
      const p = progress({ title: "Probearbeit wird erzeugt …", steps: [["draft", "Aufgaben schreiben"], ["critique", "Gegen die Quellen prüfen"], ["revise", "Überarbeiten"]],
        note: "Das dauert je nach KI ein paar Minuten." });
      out.replaceChildren(p.el);
      const unlisten = await listen("gen-step", (k) => p.step(k));
      try {
        const made = await call("probe_make", { id: a.id, count: Number(count.value) || 8, types: chosen.length === TYPES.length ? [] : chosen, difficulty: diff.value,
          minutes: Number(minutes.value) || null, points: Number(points.value) || null, ai: wahl.value ?? null });
        p.stop();
        out.replaceChildren(h("div", { class: "card", role: "status" }, h("p", {}, `${made.title}: ${made.questions} Aufgaben${made.time_limit_minutes ? `, ${made.time_limit_minutes} Minuten` : ""} (KI: ${made.model}). Die Note folgt dem üblichen IHK-Schlüssel, der noch nicht geprüft ist.`),
          h("div", { class: "row" }, h("button", { class: "primary", id: "pr-play", onclick: () => nav.go("pruefung", { subjectId: a.subject_id, examId: made.exam_id }) }, "Jetzt durchspielen"))));
      } catch (e) { p.stop(); out.replaceChildren(errorBox(e, nav)); }
      unlisten();
      go.disabled = false;
    });
    slot.replaceChildren(h("section", { class: "card", "aria-label": "Probearbeit erzeugen" }, h("h3", {}, "Probearbeit erzeugen"),
      h("p", { class: "hint" }, "Aus den Lernstellen und Themen dieser Arbeit, jede Aufgabe mit Quelle."),
      h("div", { class: "form grid" }, field("Anzahl Aufgaben (1–15)", count), field("Schwierigkeit", diff), field("Zeit in Minuten (0 = ohne)", minutes), field("Gesamtpunkte (Richtwert)", points)),
      h("div", { class: "form" }, h("span", { class: "lbl" }, "Aufgabenmix"), types), wahl.el, h("div", { class: "row" }, go), out));
    wahl.refresh(a.subject_id);
  }

  // Nach der Arbeit: Note/Ergebnis und Notizen.
  function result(a) {
    const grade = h("input", { type: "text", id: "r-grade", value: a.grade ?? "", placeholder: "z. B. 2 oder 78 %" });
    const notes = h("textarea", { id: "r-notes", rows: "3", placeholder: "Was lief gut, was nicht?" });
    notes.value = a.result_notes ?? "";
    const host = extra(a);
    host.dataset.view = "res";
    host.replaceChildren(h("section", { class: "card", "aria-label": "Ergebnis eintragen" }, h("h3", {}, "Ergebnis eintragen"),
      h("div", { class: "form" }, h("label", {}, "Note oder Ergebnis", grade), h("label", {}, "Notizen", notes)),
      h("div", { class: "row end" }, h("button", { onclick: () => host.replaceChildren() }, "Abbrechen"),
        h("button", { class: "primary", id: "r-save", onclick: async () => {
          try { await call("assessment_result", { id: a.id, grade: grade.value || null, notes: notes.value }); toast("Gespeichert."); load(); } catch (e) { toast(friendly(e)); }
        } }, "Speichern"))));
  }

  function ask(a) {
    const li = box.querySelector(`[data-id="${a.id}"]`);
    li.append(h("div", { class: "row", role: "alert" }, `„${a.title}“ wirklich löschen?`,
      h("button", { class: "primary", id: "adel", onclick: async () => { try { await call("assessment_delete", { id: a.id }); toast("Gelöscht."); load(); } catch (e) { toast(friendly(e)); } } }, "Ja, löschen"),
      h("button", { onclick: load }, "Abbrechen")));
  }

  function edit(a) {
    if (subjects.length === 0) { toast("Lege zuerst ein Fach an."); return; }
    const subj = h("select", { id: "a-subj", "aria-label": "Fach" }, subjects.map((s) => h("option", { value: s.id }, s.name)));
    subj.value = a?.subject_id ?? (filter.value || subjects[0].id);
    const title = h("input", { type: "text", id: "a-title", value: a?.title ?? "", placeholder: "z. B. Klassenarbeit 2" });
    const kind = h("select", { id: "a-kind", "aria-label": "Art" }, KINDS.map(([v, l]) => h("option", { value: v }, l)));
    kind.value = a?.kind ?? "klassenarbeit";
    const date = h("input", { type: "date", id: "a-date", value: a?.due_date ?? "" });
    const topics = h("textarea", { id: "a-topics", rows: "3", placeholder: "Ein Thema pro Zeile oder mit Komma getrennt" });
    topics.value = (a?.topics ?? []).join("\n");
    const notes = h("textarea", { id: "a-notes", rows: "3", placeholder: "Hinweise, z. B. was die Lehrkraft gesagt hat" });
    notes.value = a?.notes ?? "";
    const err = h("p", { class: "error", role: "alert", hidden: true });
    const save = async () => {
      err.hidden = true;
      const input = { subject_id: subj.value, title: title.value, kind: kind.value, due_date: date.value || null, notes: notes.value, status: a?.status ?? null,
        topics: topics.value.split(/[\n,;]/).map((t) => t.trim()).filter(Boolean) };
      try {
        if (a) await call("assessment_update", { id: a.id, input }); else await call("assessment_create", { input });
        formBox.replaceChildren(); toast("Gespeichert."); load();
      } catch (e) { err.textContent = friendly(e); err.hidden = false; title.focus(); }
    };
    formBox.replaceChildren(h("section", { class: "card", "aria-label": a ? "Arbeit bearbeiten" : "Neue Arbeit" }, h("h2", {}, a ? "Arbeit bearbeiten" : "Neue Arbeit"),
      h("div", { class: "form grid" },
        h("label", { class: "field" }, h("span", { class: "lbl" }, "Fach"), subj), h("label", { class: "field" }, h("span", { class: "lbl" }, "Art"), kind),
        h("label", { class: "field" }, h("span", { class: "lbl" }, "Titel"), title), h("label", { class: "field" }, h("span", { class: "lbl" }, "Datum (optional)"), date)),
      h("div", { class: "form" }, h("label", {}, "Themen", topics), h("label", {}, "Hinweise", notes)), err,
      h("div", { class: "row end" }, h("button", { onclick: () => formBox.replaceChildren() }, "Abbrechen"), h("button", { class: "primary", id: "asave", onclick: save }, "Speichern"))));
    title.focus();
  }
  await load();
}
