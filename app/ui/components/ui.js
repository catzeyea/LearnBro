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

/** Leerzustand mit Erklärung und optionalem Knopf. */
export const emptyState = (title, text, action) => h("div", { class: "card empty" }, h("h2", {}, title), h("p", {}, text), action);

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
