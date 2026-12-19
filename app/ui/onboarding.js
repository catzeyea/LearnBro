// Kurzes Onboarding (#197): drei Schritte beim ersten Start, jederzeit überspringbar (Knopf oder Esc), danach nie wieder von selbst.
import { h } from "./dom.js";
import { icon } from "./icons.js";
import { button, dialog, meter } from "./components/ui.js";

const KEY = "lb.onboarding.gesehen";
export const STEPS = [
  { icon: "inbox", title: "1. Material hinzufügen", text: "Wirf deine PDFs, Folien oder deinen Moodle-Kurs in LearnBro. Die App liest den Text und merkt sich, woher jede Stelle stammt." },
  { icon: "cards", title: "2. Karten und Lernzettel erzeugen", text: "Eine KI macht aus deinem Material Lernkarten und Zusammenfassungen. Jede nennt ihre Quelle. Läuft die KI lokal, bleibt alles auf deinem Rechner." },
  { icon: "flame", title: "3. Jeden Tag ein bisschen lernen", text: "„Heute“ zeigt dir den nächsten Schritt. Kurze Lektionen, ein Tagesziel und deine Serie halten dich dran." },
];

export const onboardingSeen = () => { try { return localStorage.getItem(KEY) === "1"; } catch { return true; } };
const markSeen = () => { try { localStorage.setItem(KEY, "1"); } catch { /* egal */ } };
export const resetOnboarding = () => { try { localStorage.removeItem(KEY); } catch { /* egal */ } };

/** Onboarding öffnen. `onDone(finished)`: true, wenn bis zum Ende durchgeklickt, false beim Überspringen. */
export function startOnboarding(onDone = () => {}) {
  document.getElementById("onboarding")?.remove();
  let i = 0, finished = false;
  const body = h("div", { class: "onboarding-body" });
  const actions = h("div", { class: "row end onboarding-actions" });
  const d = dialog("Willkommen bei LearnBro", body, actions);
  d.el.id = "onboarding";
  const draw = () => {
    const s = STEPS[i], last = i === STEPS.length - 1;
    body.replaceChildren(h("p", { class: "hint", id: "onb-step" }, `Schritt ${i + 1} von ${STEPS.length}`),
      meter(i + 1, STEPS.length, `Schritt ${i + 1} von ${STEPS.length}`, "blue"),
      h("div", { class: "onb-step" }, h("span", { class: "onb-ico", "aria-hidden": "true" }, icon(s.icon)), h("div", {}, h("h3", {}, s.title), h("p", {}, s.text))));
    actions.replaceChildren(
      button("Überspringen", { variant: "link", id: "onb-skip", onclick: () => d.close() }),
      i > 0 && button("Zurück", { id: "onb-back", onclick: () => { i--; draw(); } }),
      button(last ? "Los geht’s" : "Weiter", { variant: "primary", id: "onb-next", onclick: () => { if (last) { finished = true; d.close(); } else { i++; draw(); } } }));
    actions.querySelector("#onb-next").focus();
  };
  // Esc und Schließen zählen als Überspringen; gesehen ist es in beiden Fällen
  d.el.addEventListener("close", () => { markSeen(); onDone(finished); });
  d.open();
  draw();
  return d;
}
