// Motivation: XP (auf diesem Gerät gespeichert), Animationen. Die Lernserie (Streak) kommt aus dem Kern (`home.streak_days`).
import { h } from "./dom.js";
import { icon } from "./icons.js";

const KEY = "lb.xp";
const today = () => { const d = new Date(); return `${d.getFullYear()}-${d.getMonth() + 1}-${d.getDate()}`; };
function read() {
  try { const v = JSON.parse(localStorage.getItem(KEY)); if (v && Number.isFinite(v.total)) return v; } catch { /* leer */ }
  return { total: 0, day: today(), today: 0 };
}
/** XP gesamt und heute. */
export function xp() { const v = read(); return { total: v.total, today: v.day === today() ? v.today : 0 }; }

/** XP für eine abgeschlossene Lektion: 10 Grundpunkte, 2 je gewusster Karte, 1 je „Nochmal“-Karte. Ohne Karten gibt es nichts. */
export const lessonXp = (cards, again) => (cards > 0 ? 10 + 2 * Math.max(cards - again, 0) + again : 0);

/** XP gutschreiben (nur ganze, positive Zahlen). */
export function addXp(n) {
  n = Math.floor(n);
  if (!(n > 0)) return xp();
  const v = read(), same = v.day === today();
  const next = { total: v.total + n, day: today(), today: (same ? v.today : 0) + n };
  localStorage.setItem(KEY, JSON.stringify(next));
  return xp();
}

export const reducedMotion = () => matchMedia("(prefers-reduced-motion: reduce)").matches;

/** Zahl hochzählen (bei reduzierter Bewegung sofort der Endwert). */
export function countUp(el, to, ms = 900) {
  if (reducedMotion() || to <= 0) { el.textContent = String(to); return; }
  const t0 = performance.now();
  const step = (t) => { const p = Math.min((t - t0) / ms, 1); el.textContent = String(Math.round(to * p)); if (p < 1) requestAnimationFrame(step); };
  requestAnimationFrame(step);
}

/** Konfetti als reine CSS-Animation (Positionen über Klassen, die App-CSP verbietet style-Attribute). Bei reduzierter Bewegung ausgeblendet. */
export const confetti = () => h("div", { class: "confetti", "aria-hidden": "true" }, Array.from({ length: 14 }, (_, n) => h("i", { class: `c${n % 7}` })));

/** Kennzahlen für die Startseite: Serie, XP, Tagesziel. */
export function statusBar(home) {
  const x = xp();
  const chip = (id, ic, value, label, cls = "") => h("div", { class: `status-chip ${cls}`.trim(), id }, icon(ic), h("b", {}, value), h("span", {}, label));
  return h("div", { class: "status-bar", role: "group", "aria-label": "Dein Stand" },
    home.show_streak === false ? null : chip("st-streak", "flame", home.streak_days, home.streak_days === 1 ? "Tag in Folge" : "Tage in Folge", "flame"),
    chip("st-xp", "star", x.total, x.today > 0 ? `XP (+${x.today} heute)` : "XP", "xp"),
    home.daily_goal ? chip("st-goal", "check", `${Math.min(home.today, home.daily_goal)}/${home.daily_goal}`, "Tagesziel", home.today >= home.daily_goal ? "goal-chip done" : "goal-chip") : null);
}

// Tagesziel erreicht (#198): kurze Bestätigung, einmal pro Tag, jederzeit überspringbar (Knopf, Esc oder Klick daneben).
const GOAL_KEY = "lb.goal.gefeiert";
const dayKey = () => { const d = new Date(); return `${d.getFullYear()}-${d.getMonth() + 1}-${d.getDate()}`; };

/** Wurde das Tagesziel durch die gerade gelernten Karten (`done`) erst jetzt erreicht und heute noch nicht gefeiert? */
export function goalJustReached(home, done) {
  const goal = home?.daily_goal ?? 0;
  if (!(goal > 0) || !(done > 0)) return false;
  if (!(home.today < goal && home.today + done >= goal)) return false;
  try { return localStorage.getItem(GOAL_KEY) !== dayKey(); } catch { return true; }
}

/** Kleine Karte „Tagesziel geschafft“ mit Konfetti. Verschwindet nach wenigen Sekunden von selbst; `Überspringen` blendet sie sofort aus. */
export function goalCelebration(home, onClose = () => {}) {
  try { localStorage.setItem(GOAL_KEY, dayKey()); } catch { /* egal */ }
  const streak = home.show_streak === false ? 0 : (home.streak_days ?? 0);
  const box = h("div", { class: "celebrate", id: "goal-celebrate", role: "status" });
  const close = () => { if (!box.isConnected) return; box.remove(); document.removeEventListener("keydown", onKey); onClose(); };
  const onKey = (e) => { if (e.key === "Escape") close(); };
  document.addEventListener("keydown", onKey);
  box.addEventListener("animationend", (e) => { if (e.animationName === "celebrate-out") close(); });
  box.append(confetti(), icon("check"), h("h2", {}, "Tagesziel geschafft! 🎯"),
    h("p", {}, `${home.daily_goal} Karten für heute sind erledigt.`, streak > 0 && ` Serie: ${streak} ${streak === 1 ? "Tag" : "Tage"} in Folge.`),
    h("button", { type: "button", id: "goal-skip", class: "primary", onclick: close }, "Weiter"));
  return box;
}
