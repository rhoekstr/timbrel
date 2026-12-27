// What the mixer keeps on this device: the last mix, as a link, and the sleep timer.
const KEY = "timbrel-mixer";

/** What was kept, or an empty object. A browser may refuse to keep anything. */
export function readSaved() {
  try {
    const { mix, minutes } = JSON.parse(localStorage.getItem(KEY));
    return { mix: typeof mix === "string" ? mix : undefined, minutes };
  } catch {
    return {};
  }
}

export function forget() {
  try {
    localStorage.removeItem(KEY);
  } catch {
    // Then nothing was kept.
  }
}

/** @param {{mix: string, minutes: number}} kept */
export function save(kept) {
  try {
    localStorage.setItem(KEY, JSON.stringify(kept));
  } catch {
    // Then the mix is gone when the page closes, and everything else works.
  }
}
