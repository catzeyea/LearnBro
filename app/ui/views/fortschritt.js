// Fortschritt: Woche, Lernserie und Punkte, Schwachstellen. Eigener Hauptbereich (#193).
import { call, tzOffsetSecs } from "../api.js";
import { errorBox } from "../errors.js";
import { h } from "../dom.js";
import { statsCard } from "../stats.js";
import { statusBar } from "../gamify.js";
import { weakList } from "../weak.js";

export async function render(root, nav) {
  root.replaceChildren(h("h1", {}, "Fortschritt"), h("p", { class: "lead" }, "Was du schon geschafft hast und wo es noch hakt."));
  let home;
  try { home = await call("home", { tzOffsetSecs: tzOffsetSecs() }); } catch (e) { root.append(errorBox(e, nav)); return; }
  const weak = await call("weak_topics", { limit: 5 }).catch(() => []);
  root.append(statusBar(home));
  const week = await statsCard({ weekGoal: home.daily_goal * 7 });
  if (week) root.append(week);
  root.append(h("h2", {}, "Hier hakt es noch"),
    weak.length > 0 ? weakList(weak, nav) : h("p", { class: "hint", id: "weak-none" }, "Noch keine Schwachstellen: Sie erscheinen, sobald du Karten beantwortet hast."));
}
