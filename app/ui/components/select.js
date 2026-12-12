// Eigene Auswahlliste statt der Betriebssystem-Darstellung (#124).
// Jedes `<select>` der App wird automatisch erweitert: Das echte Element bleibt als Quelle der Wahrheit
// (gleiche API: `value`, `change`, `selectedOptions`, `disabled`, `hidden`), sichtbar sind Auslöser und Liste.
// Optionen können `data-sub` (Untertitel) und `data-icon` haben. Ab 8 Einträgen gibt es eine Suche.
// Barrierefreiheit nach WAI-ARIA (Select-Only-Combobox mit Listbox): Pfeiltasten, Tippen springt,
// Home/End, Esc schließt und gibt den Fokus zurück, Enter/Leertaste wählt.
const SEARCH_FROM = 8;
let uid = 0;
const valueDesc = Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value");

export function enhanceSelect(sel) {
  if (sel.dataset.enhanced || sel.closest(".dd")) return;
  sel.dataset.enhanced = "1";
  const id = `dd${++uid}`;
  const wrap = document.createElement("span");
  wrap.className = "dd";
  sel.before(wrap);
  sel.classList.add("sr-only");
  sel.tabIndex = -1;
  sel.setAttribute("aria-hidden", "true");
  const btn = document.createElement("button");
  btn.type = "button";
  btn.className = "dd-btn";
  btn.setAttribute("role", "combobox");
  btn.setAttribute("aria-haspopup", "listbox");
  btn.setAttribute("aria-expanded", "false");
  btn.setAttribute("aria-controls", `${id}-list`);
  const label = document.createElement("span");
  label.className = "dd-label";
  const caret = document.createElement("span");
  caret.className = "dd-caret";
  caret.setAttribute("aria-hidden", "true");
  caret.textContent = "▾";
  btn.append(label, caret);
  const pop = document.createElement("div");
  pop.className = "dd-pop";
  pop.hidden = true;
  const list = document.createElement("ul");
  list.id = `${id}-list`;
  list.setAttribute("role", "listbox");
  if (sel.multiple) list.setAttribute("aria-multiselectable", "true");
  pop.append(list);
  wrap.append(sel, btn, pop);
  let items = [];
  let active = -1;
  let typed = "";
  let typedTimer;
  let search = null;

  const opts = () => [...sel.options];
  const naming = () => {
    const name = sel.getAttribute("aria-label");
    if (name) btn.setAttribute("aria-label", name);
    else if (sel.id) { const l = document.querySelector(`label[for="${sel.id}"]`); if (l) { l.id ||= `${id}-lbl`; btn.setAttribute("aria-labelledby", l.id); } }
  };
  const sync = () => {
    const chosen = opts().filter((o) => o.selected);
    label.textContent = sel.multiple ? (chosen.length ? `${chosen.length} ausgewählt` : "Nichts gewählt") : (chosen[0]?.text ?? "");
    btn.disabled = sel.disabled;
    wrap.hidden = sel.hidden;
    if (sel.hidden) { const p = wrap.previousElementSibling; if (p?.tagName === "LABEL") p.hidden = true; }
    naming();
  };
  const build = (filter = "") => {
    list.replaceChildren();
    items = [];
    for (const o of opts()) {
      if (filter && !`${o.text} ${o.dataset.sub ?? ""}`.toLowerCase().includes(filter.toLowerCase())) continue;
      const li = document.createElement("li");
      li.id = `${id}-o${items.length}`;
      li.setAttribute("role", "option");
      li.setAttribute("aria-selected", String(o.selected));
      li.className = "dd-opt";
      if (o.disabled) li.setAttribute("aria-disabled", "true");
      if (o.dataset.icon) { const ic = document.createElement("span"); ic.className = "dd-ico"; ic.setAttribute("aria-hidden", "true"); ic.textContent = o.dataset.icon; li.append(ic); }
      const txt = document.createElement("span");
      txt.className = "dd-txt";
      txt.textContent = o.text;
      li.append(txt);
      if (o.dataset.sub) { const sub = document.createElement("small"); sub.textContent = o.dataset.sub; txt.append(sub); }
      if (sel.multiple) li.prepend(Object.assign(document.createElement("span"), { className: "dd-check", textContent: o.selected ? "☑" : "☐", ariaHidden: "true" }));
      li.addEventListener("mousedown", (e) => e.preventDefault());
      li.addEventListener("click", () => choose(o));
      list.append(li);
      items.push({ li, o });
    }
    if (items.length === 0) { const e = document.createElement("li"); e.className = "dd-empty"; e.textContent = "Nichts gefunden"; list.append(e); }
  };
  const mark = (i) => {
    active = Math.max(0, Math.min(items.length - 1, i));
    items.forEach((x, k) => x.li.classList.toggle("active", k === active));
    const cur = items[active]?.li;
    if (cur) { (search ?? btn).setAttribute("aria-activedescendant", cur.id); cur.scrollIntoView?.({ block: "nearest" }); }
  };
  const place = () => {
    const r = btn.getBoundingClientRect();
    const below = innerHeight - r.bottom - 8, above = r.top - 8;
    const up = below < 180 && above > below;
    pop.style.minWidth = `${r.width}px`;
    pop.style.left = `${Math.max(8, Math.min(r.left, innerWidth - pop.offsetWidth - 8))}px`;
    pop.style.maxHeight = `${Math.max(120, Math.min(300, up ? above : below))}px`;
    pop.style.top = up ? "" : `${r.bottom + 4}px`;
    pop.style.bottom = up ? `${innerHeight - r.top + 4}px` : "";
    pop.classList.toggle("up", up);
  };
  const isOpen = () => !pop.hidden;
  const open = () => {
    if (isOpen() || sel.disabled) return;
    build();
    pop.hidden = false;
    btn.setAttribute("aria-expanded", "true");
    if (opts().length >= SEARCH_FROM) {
      search = document.createElement("input");
      search.type = "search";
      search.className = "dd-search";
      search.placeholder = "Suchen …";
      search.setAttribute("aria-label", "Liste durchsuchen");
      search.addEventListener("input", () => { build(search.value); mark(0); });
      pop.prepend(search);
      search.focus();
    }
    place();
    mark(Math.max(0, items.findIndex((x) => x.o.selected)));
    addEventListener("resize", close, { once: true });
    addEventListener("scroll", onScroll, true);
    document.addEventListener("mousedown", onOutside, true);
  };
  const onScroll = (e) => { if (!pop.contains(e.target)) close(); };
  const onOutside = (e) => { if (!wrap.contains(e.target)) close(false); };
  function close(refocus = true) {
    if (!isOpen()) return;
    pop.hidden = true;
    search?.remove(); search = null;
    btn.setAttribute("aria-expanded", "false");
    btn.removeAttribute("aria-activedescendant");
    removeEventListener("scroll", onScroll, true);
    document.removeEventListener("mousedown", onOutside, true);
    if (refocus) btn.focus();
  }
  function choose(o) {
    if (o.disabled) return;
    if (sel.multiple) { o.selected = !o.selected; sync(); build(search?.value ?? ""); mark(active); }
    else { valueDesc.set.call(sel, o.value); sync(); close(); }
    sel.dispatchEvent(new Event("input", { bubbles: true }));
    sel.dispatchEvent(new Event("change", { bubbles: true }));
  }
  const onKey = (e) => {
    if (!isOpen()) {
      if (["ArrowDown", "ArrowUp", "Enter", " "].includes(e.key)) { e.preventDefault(); open(); }
      else if (e.key.length === 1 && !e.ctrlKey && !e.metaKey && !sel.multiple) { jump(e.key, true); }
      return;
    }
    if (e.key === "ArrowDown") { e.preventDefault(); mark(active + 1); }
    else if (e.key === "ArrowUp") { e.preventDefault(); mark(active - 1); }
    else if (e.key === "Home" && !search) { e.preventDefault(); mark(0); }
    else if (e.key === "End" && !search) { e.preventDefault(); mark(items.length - 1); }
    else if (e.key === "Enter" || (e.key === " " && !search)) { e.preventDefault(); if (items[active]) choose(items[active].o); }
    else if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); close(); }
    else if (e.key === "Tab") close(false);
    else if (e.key.length === 1 && !search && !e.ctrlKey && !e.metaKey) jump(e.key, false);
  };
  // Tippen springt zum nächsten Eintrag, der so beginnt.
  const jump = (ch, direct) => {
    clearTimeout(typedTimer);
    typed += ch.toLowerCase();
    typedTimer = setTimeout(() => (typed = ""), 700);
    const all = direct ? opts() : items.map((x) => x.o);
    const from = direct ? sel.selectedIndex + (typed.length === 1 ? 1 : 0) : active + (typed.length === 1 ? 1 : 0);
    for (let k = 0; k < all.length; k++) {
      const idx = (from + k) % all.length;
      if (all[idx].text.toLowerCase().startsWith(typed)) {
        if (direct) { valueDesc.set.call(sel, all[idx].value); sync(); sel.dispatchEvent(new Event("change", { bubbles: true })); }
        else mark(idx);
        return;
      }
    }
  };
  btn.addEventListener("click", () => (isOpen() ? close() : open()));
  btn.addEventListener("keydown", onKey);
  pop.addEventListener("keydown", onKey);
  btn.addEventListener("blur", () => setTimeout(() => { if (isOpen() && !wrap.contains(document.activeElement)) close(false); }, 0));
  // Programmatische Änderungen am echten Element übernehmen.
  Object.defineProperty(sel, "value", { get: () => valueDesc.get.call(sel), set: (v) => { valueDesc.set.call(sel, v); sync(); }, configurable: true });
  new MutationObserver(sync).observe(sel, { childList: true, subtree: true, attributes: true, attributeFilter: ["disabled", "hidden", "aria-label"] });
  sel.addEventListener("change", sync);
  sync();
}

/** Alle vorhandenen und später eingefügten `<select>` erweitern. */
export function enhanceAll(root = document) {
  const run = (node) => {
    if (node.nodeType !== 1) return;
    if (node.tagName === "SELECT") enhanceSelect(node);
    node.querySelectorAll?.("select").forEach(enhanceSelect);
  };
  run(root.body ?? root);
  new MutationObserver((list) => list.forEach((m) => m.addedNodes.forEach(run))).observe(root.body ?? root, { childList: true, subtree: true });
}
