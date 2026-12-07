// Line icons from Lucide (https://lucide.dev, ISC, see third_party/LUCIDE-LICENSE.txt), lucide-static 1.88.0.
// Original 24x24 paths, unchanged. Shown at the same size as before (20 px box, 16 px in small buttons) with a 1.5 px stroke that does not scale (vector-effect in styles.css).
const wrap = (d: string, fill = 'none') =>
  `<svg viewBox="0 0 24 24" width="20" height="20" fill="${fill}" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">${d}</svg>`;

export const icons = {
  refresh: wrap('<path d="M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8" /><path d="M21 3v5h-5" /><path d="M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16" /><path d="M8 16H3v5" />'),  // refresh-cw
  gear: wrap('<path d="M9.671 4.136a2.34 2.34 0 0 1 4.659 0 2.34 2.34 0 0 0 3.319 1.915 2.34 2.34 0 0 1 2.33 4.033 2.34 2.34 0 0 0 0 3.831 2.34 2.34 0 0 1-2.33 4.033 2.34 2.34 0 0 0-3.319 1.915 2.34 2.34 0 0 1-4.659 0 2.34 2.34 0 0 0-3.32-1.915 2.34 2.34 0 0 1-2.33-4.033 2.34 2.34 0 0 0 0-3.831A2.34 2.34 0 0 1 6.35 6.051a2.34 2.34 0 0 0 3.319-1.915" /><circle cx="12" cy="12" r="3" />'),  // settings
  minimize: wrap('<path d="M5 12h14" />'),  // minus
  maximize: wrap('<rect width="18" height="18" x="3" y="3" rx="2" />'),  // square
  close: wrap('<path d="M18 6 6 18" /><path d="m6 6 12 12" />'),  // x
  grid: wrap('<rect width="7" height="7" x="3" y="3" rx="1" /><rect width="7" height="7" x="14" y="3" rx="1" /><rect width="7" height="7" x="14" y="14" rx="1" /><rect width="7" height="7" x="3" y="14" rx="1" />'),  // layout-grid
  list: wrap('<path d="M3 5h.01" /><path d="M3 12h.01" /><path d="M3 19h.01" /><path d="M8 5h13" /><path d="M8 12h13" /><path d="M8 19h13" />'),  // list
  search: wrap('<path d="m21 21-4.34-4.34" /><circle cx="11" cy="11" r="8" />'),  // search
  folder: wrap('<path d="M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z" />'),  // folder
  more: wrap('<circle cx="12" cy="12" r="1" /><circle cx="19" cy="12" r="1" /><circle cx="5" cy="12" r="1" />'),  // ellipsis
  external: wrap('<path d="M15 3h6v6" /><path d="M10 14 21 3" /><path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6" />'),  // external-link
  arrowLeft: wrap('<path d="m12 19-7-7 7-7" /><path d="M19 12H5" />'),  // arrow-left
  arrowRight: wrap('<path d="M5 12h14" /><path d="m12 5 7 7-7 7" />'),  // arrow-right
  download: wrap('<path d="M12 15V3" /><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4" /><path d="m7 10 5 5 5-5" />'),  // download
  play: wrap('<path d="M5 5a2 2 0 0 1 3.008-1.728l11.997 6.998a2 2 0 0 1 .003 3.458l-12 7A2 2 0 0 1 5 19z" />'),  // play
  trash: wrap('<path d="M10 11v6" /><path d="M14 11v6" /><path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6" /><path d="M3 6h18" /><path d="M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2" />'),  // trash-2
  info: wrap('<circle cx="12" cy="12" r="10" /><path d="M12 16v-4" /><path d="M12 8h.01" />'),  // info
  check: wrap('<path d="M20 6 9 17l-5-5" />'),  // check
  alert: wrap('<path d="m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3" /><path d="M12 9v4" /><path d="M12 17h.01" />'),  // triangle-alert
  // Lucide pin, tilted 45 degrees (head to the upper right) and scaled to stay inside the box.
  pin: wrap('<g transform="translate(12 12) rotate(45) scale(0.88) translate(-12 -12)"><path d="M12 17v5" /><path d="M9 10.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24V16a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1v-.76a2 2 0 0 0-1.11-1.79l-1.78-.9A2 2 0 0 1 15 10.76V7a1 1 0 0 1 1-1 2 2 0 0 0 0-4H8a2 2 0 0 0 0 4 1 1 0 0 1 1 1z" /></g>'),  // pin
  /** Pinned: the same pin, filled. */
  pinFilled: wrap('<g transform="translate(12 12) rotate(45) scale(0.88) translate(-12 -12)"><path d="M12 17v5" /><path d="M9 10.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24V16a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1v-.76a2 2 0 0 0-1.11-1.79l-1.78-.9A2 2 0 0 1 15 10.76V7a1 1 0 0 1 1-1 2 2 0 0 0 0-4H8a2 2 0 0 0 0 4 1 1 0 0 1 1 1z" /></g>', 'currentColor'),
};

/** NIMVORO mark: the N from the app icon, flat, one solid colour (set by the parent through currentColor), no tile. */
export const logo = `<svg viewBox="36 36 184 184" width="20" height="20" fill="none" stroke="currentColor" stroke-width="26" stroke-linecap="round" stroke-linejoin="round"><path d="M70 196V60L186 196V60"/></svg>`;
