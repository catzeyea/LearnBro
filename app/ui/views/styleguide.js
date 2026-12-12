// Interne Seite für die Entwicklung: zeigt alle Bausteine (Grundlage für Screenshot-Tests). Aufruf: #styleguide
import { h, toast } from "../dom.js";
import { ICON_NAMES, icon } from "../icons.js";
import { bar, button, card, chip, dialog, emptyState, notice, skeleton } from "../components/ui.js";

export async function render(root) {
  root.replaceChildren(h("div", { class: "sg" },
    h("h1", {}, "Styleguide"), h("p", { class: "lead" }, "Alle Bausteine der Oberfläche an einem Ort. Nur für die Entwicklung, nicht im Menü."),
    h("section", { id: "sg-buttons" }, h("h2", {}, "Buttons"), h("div", { class: "row" },
      button("Normal"), button("Primär", { variant: "primary" }), button("Gefährlich", { variant: "danger" }), button("Link", { variant: "link" }),
      button("Deaktiviert", { disabled: true }), button("", { iconName: "plus", label: "Hinzufügen" }))),
    h("section", { id: "sg-icons" }, h("h2", {}, "Icons"), h("div", { class: "row ico" }, ICON_NAMES.map((n) => h("span", { class: "ico", title: n }, icon(n))))),
    h("section", { id: "sg-cards" }, h("h2", {}, "Karte, Chip, Fortschritt"), card("Titel der Karte", h("p", {}, "Text in einer Karte."),
      h("div", { class: "row" }, chip("neutral"), chip("lokal", "local"), chip("Cloud", "cloud"), chip("aus", "off")), bar(60, 100, "Beispiel 60 Prozent"))),
    h("section", { id: "sg-notices" }, h("h2", {}, "Hinweisboxen"), notice("info", "Das ist eine Information."), notice("ok", "Das hat geklappt."),
      notice("warn", "Das solltest du wissen.", "Achtung"), notice("error", "Das hat nicht geklappt. So geht es weiter: …", "Fehler")),
    h("section", { id: "sg-states" }, h("h2", {}, "Lade- und Leerzustand"), skeleton(2), emptyState("Noch nichts da", "Sobald du Material hinzufügst, erscheint es hier.", button("Material hinzufügen", { variant: "primary" }))),
    h("section", { id: "sg-dialog" }, h("h2", {}, "Dialog und Toast"), h("div", { class: "row" },
      button("Dialog öffnen", { id: "sg-open", onclick: () => { const d = dialog("Beispiel-Dialog", h("p", {}, "Der Fokus bleibt im Dialog, Esc schließt."), [button("Schließen", { variant: "primary", onclick: () => d.close() })]); d.open(); } }),
      button("Toast zeigen", { onclick: () => toast("Gespeichert.") }))),
    h("section", { id: "sg-forms" }, h("h2", {}, "Formularelemente"), h("div", { class: "form grid" },
      h("label", { class: "field" }, h("span", { class: "lbl" }, "Text"), h("input", { type: "text", value: "Beispiel" })),
      h("label", { class: "field" }, h("span", { class: "lbl" }, "Auswahl"), h("select", {}, h("option", {}, "Eins"), h("option", {}, "Zwei"))),
      h("label", { class: "check" }, h("input", { type: "checkbox", checked: true }), " Checkbox")))));
}
