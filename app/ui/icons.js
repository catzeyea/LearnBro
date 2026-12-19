// Einheitliches Icon-Set, lokal eingebunden (kein Netz). 24x24, Linien, `currentColor`.
const NS = "http://www.w3.org/2000/svg";
const PATHS = {
  home: "M3 11l9-8 9 8M5 10v10h14V10M10 20v-6h4v6",
  books: "M4 4h4v16H4zM10 4h4v16h-4zM16.5 5l3.5 1-3.5 14-3.5-1z",
  cards: "M7 7h13v12H7zM4 16V5h13",
  inbox: "M4 13l2-8h12l2 8M4 13v6h16v-6M4 13h5l1 2h4l1-2h5",
  note: "M6 3h9l4 4v14H6zM14 3v5h5M9 13h7M9 17h7",
  target: "M12 3a9 9 0 100 18 9 9 0 000-18zM12 8a4 4 0 100 8 4 4 0 000-8zM12 12h.01",
  chat: "M4 5h16v11H9l-5 4z",
  help: "M12 3a9 9 0 100 18 9 9 0 000-18zM9.5 9.5a2.5 2.5 0 114 2c-.8.6-1.5 1-1.5 2M12 17h.01",
  settings: "M12 8a4 4 0 100 8 4 4 0 000-8zM12 2v3M12 19v3M2 12h3M19 12h3M4.9 4.9l2.1 2.1M17 17l2.1 2.1M4.9 19.1L7 17M17 7l2.1-2.1",
  plus: "M12 5v14M5 12h14",
  check: "M5 13l4 4L19 7",
  x: "M6 6l12 12M18 6L6 18",
  info: "M12 3a9 9 0 100 18 9 9 0 000-18zM12 11v6M12 7.5h.01",
  warn: "M12 3l10 18H2zM12 10v5M12 18h.01",
  trash: "M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13",
  star: "M12 3l2.8 5.7 6.2.9-4.5 4.4 1.1 6.2L12 17.2 6.4 20.2l1.1-6.2L3 9.6l6.2-.9z",
  play: "M8 5l11 7-11 7z",
  flame: "M12 3c1 4 5 5 5 10a5 5 0 01-10 0c0-2 1-3 2-4 0 2 1 3 2 3 0-3-1-5 1-9z",
  edit: "M4 20l4-1L19 8l-3-3L5 16zM14 7l3 3",
  chart: "M4 20V10M10 20V4M16 20v-8M22 20H2",
};

/** SVG-Icon als Element. `name` aus PATHS, `label` setzt einen Namen für Screenreader (sonst dekorativ). */
export function icon(name, label) {
  const svg = document.createElementNS(NS, "svg");
  svg.setAttribute("viewBox", "0 0 24 24");
  svg.setAttribute("focusable", "false");
  svg.setAttribute("class", "icon-svg");
  if (label) { svg.setAttribute("role", "img"); svg.setAttribute("aria-label", label); } else svg.setAttribute("aria-hidden", "true");
  const p = document.createElementNS(NS, "path");
  p.setAttribute("d", PATHS[name] ?? PATHS.info);
  svg.append(p);
  return svg;
}
export const ICON_NAMES = Object.keys(PATHS);
