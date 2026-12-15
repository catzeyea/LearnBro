// Lernstatistik als Karte (Startseite): Wochenbalken, Lernzeit, fällige und gelernte Karten, Serie nur dezent.
// Alle Werte stehen zusätzlich als Tabelle da (Diagramm ist nicht die einzige Quelle).
import { call, tzOffsetSecs } from "./api.js";
import { h, plural } from "./dom.js";

const WD = ["So", "Mo", "Di", "Mi", "Do", "Fr", "Sa"];
const fmtMin = (secs) => (secs < 60 ? `${secs} s` : secs < 3600 ? `${Math.round(secs / 60)} min` : `${Math.floor(secs / 3600)} h ${String(Math.round((secs % 3600) / 60)).padStart(2, "0")} min`);
const dayName = (day) => WD[new Date(day * 86400000).getUTCDay()];
const dayDate = (day) => new Date(day * 86400000).toLocaleDateString("de-DE", { day: "2-digit", month: "2-digit", timeZone: "UTC" });

/** Liefert die Karte oder `null`, wenn die Statistik nicht geladen werden konnte. */
export async function statsCard({ weekGoal = 0 } = {}) {
  let s;
  try { s = await call("stats_overview", { tzOffsetSecs: tzOffsetSecs() }); } catch { return null; }
  const week = s.days.slice(-7);
  const max = Math.max(1, ...week.map((d) => d.cards));
  const weekCards = week.reduce((n, d) => n + d.cards, 0);
  const weekSecs = week.reduce((n, d) => n + d.secs, 0);
  const bars = h("div", { class: "weekbars", role: "img", "aria-label": `Karten pro Tag, letzte 7 Tage: ${week.map((d) => `${dayName(d.day)} ${d.cards}`).join(", ")}` },
    week.map((d, i) => {
      const bar = h("span", { class: `wbar${i === week.length - 1 ? " today" : ""}` });
      bar.style.setProperty("--h", `${Math.round((d.cards / max) * 100)}%`);
      return h("span", { class: "wcol" }, h("span", { class: "wval" }, String(d.cards)), bar, h("span", { class: "wday" }, dayName(d.day)));
    }));
  return h("section", { class: "card", id: "stats", "aria-labelledby": "stats-h" },
    h("h2", { id: "stats-h" }, "Deine Woche"), bars,
    h("p", {}, `${plural(weekCards, "Karte", "Karten")} gelernt, ${fmtMin(weekSecs)} Lernzeit in den letzten 7 Tagen.${weekGoal > 0 ? ` Wochenziel: ${plural(weekGoal, "Karte", "Karten")}.` : ""}`),
    h("p", { class: "hint" }, `${plural(s.due_now, "Karte ist", "Karten sind")} jetzt fällig. ${s.learned_cards} von ${plural(s.total_cards, "Karte", "Karten")} hast du schon mindestens einmal gelernt.`,
      s.show_streak && s.streak_days > 1 && ` Du bist seit ${s.streak_days} Tagen dabei.`),
    h("details", { class: "more" }, h("summary", {}, "Werte als Tabelle"),
      h("table", { id: "stats-table" }, h("thead", {}, h("tr", {}, ["Tag", "Karten", "Lernzeit"].map((t) => h("th", { scope: "col" }, t)))),
        h("tbody", {}, week.slice().reverse().map((d) => h("tr", {}, h("th", { scope: "row" }, `${dayName(d.day)} ${dayDate(d.day)}`), h("td", { class: "num" }, String(d.cards)), h("td", {}, d.secs ? fmtMin(d.secs) : "–")))))),
    h("p", { class: "hint" }, "Alles bleibt auf diesem Rechner und steht nicht im Lernpaket."));
}
