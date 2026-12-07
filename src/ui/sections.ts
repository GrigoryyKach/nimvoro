// Splits the filtered, sorted tool list into the sections of the main page. Pure, so it can be tested without a DOM.
export interface Sectionable {
  id: string;
  installed: unknown | null;
}

export interface Split<T> {
  pinned: T[];
  installed: T[];
  available: T[];
}

/** Pinned installed programs go to "Pinned" only; the rest keep the incoming order. Unknown ids in `pinned` are ignored here. */
export function splitSections<T extends Sectionable>(list: T[], pinned: string[]): Split<T> {
  const pins = new Set(pinned);
  const isPinned = (t: T) => !!t.installed && pins.has(t.id);
  return {
    pinned: list.filter(isPinned),
    installed: list.filter(t => t.installed && !isPinned(t)),
    available: list.filter(t => !t.installed),
  };
}
