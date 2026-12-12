// Kurzer Rundgang: hebt nacheinander Menüeinträge hervor und erklärt sie. Tastaturbedienbar, Esc beendet.
import { h } from "./dom.js";

const STOPS = [
  ["heute", "Heute", "Hier siehst du, was heute fällig ist, und den nächsten sinnvollen Schritt."],
  ["faecher", "Fächer", "Jedes Fach hat eine eigene Seite mit Tabs für Material, Lernzettel, Karten, Fragen und Prüfungen. Das Fach bleibt beim Wechsel erhalten."],
  ["material", "Material", "Zuerst kommt dein Lernstoff hinein: Dateien, Ordner oder ein Moodle-Kurs."],
  ["lernen", "Lernen", "Alle Fächer auf einen Blick: Karten wiederholen. Für ein einzelnes Fach geht das auch auf der Fachseite."],
  ["lernzettel", "Lernzettel", "Zusammenfassungen zum Durchlesen, jeder Abschnitt nennt seine Quelle."],
  ["arbeiten", "Arbeiten", "Klassenarbeit, Test oder Prüfung anlegen: mit Datum, Themen und Countdown."],
  ["pruefung", "Üben", "Eine Prüfung oder ein Übungsblatt wie im Ernstfall durchspielen und auswerten lassen."],
  ["fragen", "Fragen stellen", "Frag dein Material, die Antwort zeigt, woher sie stammt."],
  ["einstellungen", "Einstellungen", "Hier wählst du die KI (lokal oder Cloud) und legst den Datenschutz fest."],
];

export function startTour(nav) {
  document.getElementById("tour")?.remove();
  const opener = document.activeElement;
  let i = 0;
  const pop = h("div", { id: "tour", class: "tour card", role: "dialog", "aria-modal": "false", "aria-labelledby": "tour-title" });
  const mark = () => document.querySelectorAll("#navlist a.tour-on").forEach((a) => a.classList.remove("tour-on"));
  const close = () => { mark(); pop.remove(); document.removeEventListener("keydown", onKey); opener?.focus?.(); };
  const draw = () => {
    mark();
    const [id, title, text] = STOPS[i];
    document.getElementById(`nav-${id}`)?.classList.add("tour-on");
    const last = i === STOPS.length - 1;
    pop.replaceChildren(
      h("div", { class: "hint" }, `Schritt ${i + 1} von ${STOPS.length}`),
      h("h2", { id: "tour-title" }, title), h("p", {}, text),
      h("div", { class: "row" },
        i > 0 && h("button", { id: "tour-back", onclick: () => { i--; draw(); } }, "Zurück"),
        h("button", { id: "tour-next", class: "primary", onclick: () => (last ? close() : (i++, draw())) }, last ? "Fertig" : "Weiter"),
        !last && h("button", { id: "tour-end", class: "link", onclick: close }, "Beenden")));
    pop.querySelector("#tour-next").focus();
  };
  const onKey = (e) => { if (e.key === "Escape") close(); };
  document.addEventListener("keydown", onKey);
  document.body.append(pop);
  draw();
}
