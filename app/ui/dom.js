// Kleine Helfer zum Bauen von Elementen (kein innerHTML, damit Texte nie als Code laufen).
// Bedingte Kinder wie `bedingung && h(...)` ergeben `false`; ohne diesen Schutz würde
// replaceChildren/append daraus den Text „false“ machen. null, false und verschachtelte
// Listen werden hier vor dem Einfügen bereinigt.
for (const name of ["replaceChildren", "append", "prepend", "after", "before"]) {
  const original = Element.prototype[name];
  Element.prototype[name] = function (...nodes) {
    return original.apply(this, nodes.flat(Infinity).filter((n) => n != null && n !== false));
  };
}

export function h(tag, attrs = {}, ...children) {
  const el = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs ?? {})) {
    if (v === false || v == null) continue;
    if (k === "class") el.className = v;
    else if (k.startsWith("on")) el.addEventListener(k.slice(2), v);
    else el.setAttribute(k, v === true ? "" : v);
  }
  for (const c of children.flat()) {
    if (c == null || c === false) continue;
    el.append(c.nodeType ? c : document.createTextNode(String(c)));
  }
  return el;
}

export function toast(text) {
  const t = document.getElementById("toast");
  t.textContent = text;
  t.hidden = false;
  clearTimeout(toast.timer);
  toast.timer = setTimeout(() => (t.hidden = true), 3500);
}

export const plural = (n, one, many) => `${n} ${n === 1 ? one : many}`;

/** Auf der Fachseite ist das Fach vorgegeben: Auswahl auf dieses Fach setzen und ausblenden. */
export function fixSubject(nav, select) {
  if (!nav?.subject) return false;
  select.value = nav.subject;
  select.hidden = true;
  const label = select.previousElementSibling;
  if (label?.tagName === "LABEL") label.hidden = true;
  return true;
}
