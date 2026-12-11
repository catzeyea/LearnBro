// Zeigt, welche KI gerade arbeitet und ob Daten den Rechner verlassen.
import { call } from "./api.js";
import { h, toast } from "./dom.js";

/** Kurztext zu einer Aufgabe: „Ollama (gpt-oss:20b) · lokal“. */
export function describe(p) {
  if (!p) return "keine KI gewählt";
  if (!p.ready) return `${p.provider_label} · noch nicht eingerichtet`;
  return `${p.model} · ${p.local ? "lokal" : "Cloud"}`;
}

/** Eintrag für eine Aufgabe (`chat`, `sheet`, `task`, `critic`) aus dem Status. */
export const forPurpose = (status, purpose) => status?.purposes?.find((p) => p.purpose === purpose);

/**
 * Zeile „Verwendet: …“ für ein Panel. `subjectId` (optional) prüft die Cloud-Freigabe
 * und bietet sie direkt an. Rückgabe: Element und `refresh(subjectId)`.
 */
export function aiLine(purpose, nav) {
  const el = h("div", { class: "ai-line", "aria-live": "polite" }, h("span", { class: "hint" }, "KI wird geprüft …"));
  async function refresh(subjectId, overrideId) {
    let st;
    try { st = await call("ai_status"); } catch { el.replaceChildren(); return null; }
    let p = forPurpose(st, purpose);
    if (overrideId) { try { p = await call("ai_provider_status", { id: overrideId }); } catch { /* Standard zeigen */ } }
    const subj = st.subjects.find((s) => s.id === subjectId);
    const cloudBlocked = p?.ready && !p.local && subj && !subj.cloud_allowed;
    el.replaceChildren(
      h("span", { class: `chip ${p?.ready ? (p.local ? "local" : "cloud") : "off"}` }, p?.ready ? (p.local ? "lokal" : "Cloud") : "nicht bereit"),
      " ", h("span", {}, `Verwendet: ${p?.ready ? p.model : p?.provider_label ?? "keine KI"}`),
      p?.custom && h("span", { class: "hint" }, overrideId ? " (nur für diesen Lauf gewählt)" : " (für diese Aufgabe eigens gewählt)"),
      !p?.ready && h("span", { class: "hint" }, ` – ${p?.problem ?? "bitte einrichten"} `),
      (!p?.ready) && nav && h("button", { class: "link", onclick: () => nav.go("einstellungen") }, "In den Einstellungen einrichten"),
      p?.ready && !p.local && h("p", { class: "hint" }, "Textausschnitte aus dem Material gehen an diesen Anbieter."),
      cloudBlocked && h("p", { class: "warn" }, `Für „${subj.name}“ ist Cloud-KI nicht erlaubt, das Erzeugen würde abgelehnt. `,
        h("button", { onclick: async () => {
          try { await call("ai_set_cloud", { subjectId, allowed: true }); toast("Cloud-KI für dieses Fach erlaubt."); refresh(subjectId, overrideId); } catch (e) { toast(String(e)); }
        } }, "Cloud-KI für dieses Fach erlauben")));
    return { status: st, purpose: p, cloudBlocked };
  }
  return { el, refresh };
}

/** Dauerhafte Anzeige im Menü: Standard-KI, Klick öffnet die Einstellungen. */
export async function renderChip(box, nav) {
  let st;
  try { st = await call("ai_status"); } catch { box.replaceChildren(); return; }
  const active = st.providers.find((p) => p.active);
  const label = st.ready ? st.model : `${active?.label ?? "KI"}: nicht bereit`;
  box.replaceChildren(h("a", { href: "#einstellungen", class: `aichip ${st.ready ? (st.local ? "local" : "cloud") : "off"}`,
    title: st.ready ? (st.local ? "Alles bleibt auf deinem Rechner. Klick: KI-Einstellungen." : "Cloud-KI: Textausschnitte gehen an den Anbieter. Klick: KI-Einstellungen.") : "Die KI ist noch nicht eingerichtet. Klick: KI-Einstellungen." },
    h("span", { class: "chip-label" }, "KI"), h("span", { class: "chip-model" }, label),
    h("span", { class: "chip-where" }, st.ready ? (st.local ? "lokal" : "Cloud") : "einrichten")));
}
