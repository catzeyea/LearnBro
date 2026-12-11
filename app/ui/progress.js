// Gemeinsame Fortschrittsanzeige für lange Aktionen (KI, Import).
// Zeigt Drehzeichen, den aktuellen Schritt und die verstrichene Zeit.
import { h } from "./dom.js";

/** Sekunden als „45 s“ oder „2:05 min“. */
export function fmtElapsed(sec) {
  const s = Math.max(0, Math.round(sec));
  return s < 60 ? `${s} s` : `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")} min`;
}

/**
 * Baut die Anzeige. `steps`: Liste [id, Text] in Reihenfolge (optional).
 * Rückgabe: `el` zum Einfügen, `step(id, text?)` markiert den aktuellen Schritt,
 * `detail(text)` zeigt eine Zusatzzeile (z. B. „Karte 4 von 10“), `stop()` beendet die Uhr
 * und gibt die Dauer in Sekunden zurück.
 */
export function progress({ title, steps = [], note, ai } = {}) {
  const t0 = Date.now();
  const clock = h("span", { class: "elapsed" }, "0 s");
  const detailEl = h("p", { class: "hint", "aria-live": "polite" });
  const list = steps.length
    ? h("ol", { class: "gensteps" }, steps.map(([id, text]) => h("li", { "data-step": id }, text)))
    : null;
  const el = h("div", { class: "busy", role: "status" },
    h("div", { class: "busy-head" }, h("span", { class: "spinner", "aria-hidden": "true" }),
      h("b", {}, title ?? "Arbeite …"), clock),
    ai && h("p", { class: "hint" }, `KI: ${ai}`),
    note && h("p", { class: "hint" }, note), list, detailEl);
  const timer = setInterval(() => { clock.textContent = fmtElapsed((Date.now() - t0) / 1000); }, 1000);
  return {
    el,
    step(id, text) {
      if (list) {
        let seen = true;
        for (const li of list.children) {
          if (li.dataset.step === id) { li.className = "now"; seen = false; } else li.className = seen ? "done" : "";
        }
      }
      if (text) detailEl.textContent = text;
    },
    detail(text) { detailEl.textContent = text; },
    stop() { clearInterval(timer); return (Date.now() - t0) / 1000; },
  };
}

/** Hört auf ein Tauri-Ereignis. Ohne Tauri (Test) passiert nichts. */
export async function listen(name, cb) {
  try { return (await window.__TAURI__?.event?.listen(name, (e) => cb(e.payload))) ?? (() => {}); } catch { return () => {}; }
}

/**
 * Zeigt `progress` in `box`, führt `fn(p)` aus und räumt danach auf (auch bei Fehler).
 * `fn` bekommt das Fortschrittsobjekt, um Schritte zu melden.
 */
export async function withProgress(box, opts, fn) {
  const p = progress(opts);
  box.replaceChildren(p.el);
  try { return await fn(p); } finally { p.stop(); }
}
