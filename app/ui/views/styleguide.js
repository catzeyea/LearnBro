// Interne Seite für die Entwicklung: zeigt alle Bausteine (Grundlage für Screenshot-Tests). Aufruf: #styleguide
import { h, toast } from "../dom.js";
import { ICON_NAMES, icon } from "../icons.js";
import { bar, button, card, chip, dialog, emptyState, meter, notice, sectionHead, skeleton, tile } from "../components/ui.js";

export async function render(root) {
  root.replaceChildren(h("div", { class: "sg" },
    h("h1", {}, "Styleguide"), h("p", { class: "lead" }, "Alle Bausteine der Oberfläche an einem Ort. Nur für die Entwicklung, nicht im Menü."),
    h("section", { id: "sg-buttons" }, h("h2", {}, "Buttons"), h("div", { class: "row" },
      button("Normal"), button("Primär", { variant: "primary" }), button("Gefährlich", { variant: "danger" }), button("Link", { variant: "link" }),
      button("Deaktiviert", { disabled: true }), button("", { iconName: "plus", label: "Hinzufügen" }))),
    h("section", { id: "sg-tiles" }, h("h2", {}, "Auswahlkacheln und Fortschritt"), h("div", { class: "tiles" },
      tile("Normal", { key: "1" }), tile("Gewählt", { key: "2", selected: true }), tile("Richtig", { key: "3", state: "right" }), tile("Falsch", { key: "4", state: "wrong" }), tile("Deaktiviert", { key: "5", disabled: true })),
      h("div", { class: "sg-meters" }, meter(3, 10, "Beispiel grün"), meter(6, 10, "Beispiel blau", "blue"), meter(9, 10, "Beispiel gold", "gold"))),
    h("section", { id: "sg-heads" }, h("h2", {}, "Abschnittsüberschriften"), sectionHead("Mathe", "Abschnitt 1", ""), sectionHead("Deutsch", "Abschnitt 2", "blue"), sectionHead("Englisch", "Abschnitt 3", "orange"), sectionHead("Physik", "Abschnitt 4", "purple")),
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
