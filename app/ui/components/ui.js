// Komponenten-Katalog: kleine Bausteine mit festen Klassen. Beispiele zeigt `#styleguide`.
import { h } from "../dom.js";
import { icon } from "../icons.js";

/** Button. variant: "" | "primary" | "danger" | "link"; `iconName` für reine Icon-Knöpfe (dann `label` Pflicht). */
export function button(text, { variant = "", onclick, iconName, label, ...rest } = {}) {
  const cls = [variant, iconName && !text ? "icon" : ""].filter(Boolean).join(" ");
  return h("button", { type: "button", class: cls, onclick, "aria-label": iconName && !text ? label : null, ...rest }, iconName && icon(iconName), text);
}

/** Karte mit optionaler Überschrift. */
export const card = (title, ...children) => h("section", { class: "card" }, title && h("h2", {}, title), ...children);

/** Chip/Tag. tone: "" | "local" | "cloud" | "off". */
export const chip = (text, tone = "") => h("span", { class: `chip ${tone}`.trim() }, text);

/** Hinweisbox. kind: "info" | "warn" | "error" | "ok". Fehler und Warnung sind `role=alert`. */
export function notice(kind, text, title) {
  const ic = { info: "info", warn: "warn", error: "warn", ok: "check" }[kind] ?? "info";
  return h("div", { class: `notice ${kind}`, role: kind === "error" || kind === "warn" ? "alert" : "status" },
    icon(ic), h("div", {}, title && h("span", { class: "notice-title" }, title), text));
}

/** Leerzustand mit Erklärung und passender Aktion. `action` ist ein Element oder `{ label, onclick }` (wird ein primärer Knopf). */
export function emptyState(title, text, action) {
  const btn = action && !action.nodeType ? button(action.label, { variant: "primary", onclick: action.onclick }) : action;
  return h("div", { class: "card empty" }, h("h2", {}, title), h("p", {}, text), btn || null);
}

/** Formularfeld mit sichtbarer Beschriftung und optionalem Hinweis. */
export const field = (label, control, hint) => h("label", { class: "field" }, h("span", { class: "lbl" }, label), control, hint && h("small", { class: "hint" }, hint));

/** Ladezustand: graue Platzhalter statt „Lade …“. Mit `aria-busy`, damit Screenreader es erfahren. */
export const skeleton = (lines = 3) => h("div", { class: "skeleton-box", "aria-busy": "true", "aria-label": "Lädt" },
  h("span", { class: "skeleton block" }), Array.from({ length: lines }, () => h("span", { class: "skeleton" })));

/** Modaler Dialog mit Fokusfalle (natives <dialog>). Gibt { el, open, close } zurück. */
export function dialog(title, body, actions) {
  const el = h("dialog", { class: "modal", "aria-labelledby": "dlg-title" }, h("h2", { id: "dlg-title" }, title), body, h("div", { class: "row end" }, actions));
  el.addEventListener("close", () => el.remove());
  return { el, open() { document.body.append(el); el.showModal?.() ?? el.setAttribute("open", ""); }, close() { el.close?.(); } };
}

/** Fortschrittsbalken mit Beschriftung. */
export const bar = (value, max, label) => h("progress", { value, max, "aria-label": label });

/** Auswahlkachel (Antwort, Option). `state`: "" | "right" | "wrong". Gewählt wird per `aria-pressed`. */
export function tile(text, { selected = false, state = "", key, onclick, disabled = false, ...rest } = {}) {
  return h("button", { type: "button", class: `tile ${state}`.trim(), "aria-pressed": String(selected), onclick, disabled, ...rest },
    key && h("span", { class: "tile-key", "aria-hidden": "true" }, key), h("span", {}, text));
}

/** Fortschrittsbalken als Pille. `tone`: "" | "blue" | "gold". Der Anteil wird per CSSOM gesetzt (die App-CSP verbietet `style`-Attribute). */
export function meter(value, max, label, tone = "") {
  const fill = h("div", { class: "meter-fill" });
  const pct = max > 0 ? Math.max(0, Math.min(100, (value / max) * 100)) : 0;
  const el = h("div", { class: `meter ${tone}`.trim(), role: "progressbar", "aria-label": label, "aria-valuemin": "0", "aria-valuemax": String(max), "aria-valuenow": String(value) }, h("div", { class: "meter-track" }, fill));
  fill.style.setProperty("width", `${pct}%`);
  return el;
}

/** Farbige Abschnittsüberschrift. `tone`: "" (grün) | "blue" | "orange" | "purple". */
export const sectionHead = (title, text, tone = "", ...extra) => h("header", { class: `section-head ${tone}`.trim() }, h("div", {}, h("h2", {}, title), text && h("p", {}, text)), ...extra);
