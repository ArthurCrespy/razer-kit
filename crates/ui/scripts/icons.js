const PATHS = {
  lighting: '<circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M2 12h2M20 12h2M5 5l1.5 1.5M17.5 17.5 19 19M5 19l1.5-1.5M17.5 6.5 19 5"/>',
  remap: '<path d="M7 7h10l-3-3M17 17H7l3 3"/>',
  macros: '<rect x="3" y="5" width="18" height="14" rx="2"/><path d="m8 10 2 2-2 2M13 14h3"/>',
  profiles: '<path d="M4 6h16M4 12h16M4 18h10"/>',
  settings: '<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z"/>',
  keyboard: '<rect x="2" y="6" width="20" height="12" rx="2"/><path d="M6 10h.01M10 10h.01M14 10h.01M18 10h.01M7 14h10"/>',
  mouse: '<rect x="6" y="3" width="12" height="18" rx="6"/><path d="M12 7v4"/>',
  static: '<path d="M12 7a5 5 0 1 0 0 10a5 5 0 1 0 0-10"/>',
  breathing: '<path d="M3 12h3l2-5 4 10 2-5h7"/>',
  wave: '<path d="M2 12c3-6 5-6 8 0s5 6 8 0c1-2 2-3 4-3"/>',
  spectrum: '<path d="M12 4 20 18H4Z"/>',
  reactive: '<path d="M13 2 4 14h7l-1 8 9-12h-7Z"/>',
  starlight: '<path d="M12 3v4M12 17v4M3 12h4M17 12h4M6 6l2 2M16 16l2 2M6 18l2-2M16 8l2-2"/>',
  custom: '<path d="M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM14 14h6v6h-6z"/>',
  none: '<path d="M12 3v8M17.7 6.8a8 8 0 1 1-11.4 0"/>',
  default: '<path d="M4 5v5h5M4.6 10a8 8 0 1 1-.6 4"/>',
  keystroke: '<rect x="4" y="4" width="16" height="16" rx="3"/><path d="M9 16h6"/>',
  shortcut: '<rect x="3" y="3" width="12" height="12" rx="2.5"/><path d="M19 9v8a2 2 0 0 1-2 2H9"/>',
  run_macro: '<rect x="3" y="5" width="18" height="14" rx="2"/><path d="m8 10 2 2-2 2M13 14h3"/>',
  launch_app: '<path d="M14 4h6v6M20 4l-9 9M18 14v4a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h4"/>',
  disable: '<circle cx="12" cy="12" r="8"/><path d="m6.5 6.5 11 11"/>',
  plus: '<path d="M12 5v14M5 12h14"/>',
  chevron: '<path d="m6 9 6 6 6-6"/>',
  copy: '<rect x="8" y="8" width="13" height="13" rx="2"/><path d="M16 8V5a2 2 0 0 0-2-2H5a2 2 0 0 0-2 2v9a2 2 0 0 0 2 2h3"/>',
  trash: '<path d="M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13"/>',
  pencil: '<path d="M4 20h4L19 9l-4-4L4 16z"/>',
  export: '<path d="M12 15V3M7 8l5-5 5 5M4 21h16"/>',
  import: '<path d="M12 3v12M7 10l5 5 5-5M4 21h16"/>',
  timer: '<circle cx="12" cy="13" r="8"/><path d="M12 9v4l2 2M10 2h4"/>',
  arrow: '<path d="M5 12h14M13 6l6 6-6 6"/>',
  check: '<path d="m5 12 5 5 9-10"/>',
  play: '<path d="M7 5v14l12-7z"/>',
  file: '<path d="M14 3H6a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V9z"/><path d="M14 3v6h6"/>',
};

const STROKES = { keyboard: 1.6, mouse: 1.6, chevron: 2, arrow: 2, plus: 2, check: 2.2 };

export function icon(name, size = null) {
  const dimensions = size ? ` width="${size}" height="${size}"` : "";
  return `<svg${dimensions} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="${STROKES[name] ?? 1.8}" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${PATHS[name]}</svg>`;
}
