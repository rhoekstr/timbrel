// The text of your own sound: writing it, keeping it, and saying which line is wrong.
import { MAX_FILE_BYTES } from "./engine.js";
import { FIRST_SOUND, ownSound } from "./own.js";
import { SOUNDS, fileName } from "./sounds.js";
import { fetchBytes } from "./timbrel.js";

const find = (selector) => document.querySelector(selector);

/** A file to start from that is not a sound of Timbrel, because it needs someone to play it. */
const INSTRUMENT = { name: "small_organ", label: "Small organ, with keys" };

/** Where the browser keeps your sound for as long as this tab is open. */
const STORED = { file: "own-sound", draft: "own-draft" };

function store(name, text) {
  try {
    sessionStorage.setItem(name, text);
  } catch {
    // Some browsers do not allow it. Then the sound is gone when the page is.
  }
}

function stored(name) {
  try {
    return sessionStorage.getItem(name);
  } catch {
    return null;
  }
}

/** The sound that was in use when the page was last open in this tab. */
export function storedSound() {
  try {
    return ownSound(stored(STORED.file) ?? FIRST_SOUND);
  } catch {
    return ownSound(FIRST_SOUND);
  }
}

/**
 * Adds the text of your own sound to its box, and what goes with it. `inUse` gives the sound that
 * is in use, `use` puts a text to use or throws, and `save` saves a text under a name.
 */
export function addEditor(module, { inUse, use, save }) {
  module.classList.add("own");
  module.append(find("#editor").content.cloneNode(true));
  const text = find("#own-text");
  const showState = () => {
    const isUsed = text.value === inUse().file;
    find("#own-state").classList.toggle("lit", isUsed);
    find("#own-state").textContent = isUsed ? "In use" : "Not in use";
  };
  const write = (contents) => {
    text.value = contents;
    store(STORED.draft, contents);
    find("#own-problem").textContent = "";
    showState();
  };
  /** Asks first if that would lose something that was typed. */
  const mayReplace = () =>
    text.value === inUse().file || confirm("This replaces the text in the box, which is not in use yet. Go on?");
  const problem = (words) => (find("#own-problem").textContent = words);

  write(stored(STORED.draft) ?? inUse().file);
  text.addEventListener("input", () => {
    store(STORED.draft, text.value);
    showState();
  });
  find("#own-use").addEventListener("click", async () => {
    problem("");
    try {
      await use(text.value);
      store(STORED.file, text.value);
    } catch ({ message }) {
      problem(message);
      showLine(text, message);
    }
    showState();
  });
  find("#own-save").addEventListener("click", () => save(text.value, fileName(nameIn(text.value) ?? inUse().name)));
  find("#own-open").addEventListener("click", () => find("#own-file").click());
  find("#own-file").addEventListener("change", async ({ target }) => {
    const [file] = target.files;
    // So that choosing the same file again counts as a change.
    target.value = "";
    if (file && mayReplace()) write(await file.slice(0, MAX_FILE_BYTES + 1).text());
  });
  const start = find("#own-start");
  start.append(
    ...[...SOUNDS, INSTRUMENT].map(({ name, label }) => Object.assign(document.createElement("option"), { value: name, textContent: label })),
  );
  start.addEventListener("change", async () => {
    const name = start.value;
    start.value = "";
    if (!mayReplace()) return;
    try {
      const contents = new TextDecoder().decode(await fetchBytes(`sounds/${name}.json`));
      // A sound of Timbrel has its name, and a box, already.
      const isTaken = name !== INSTRUMENT.name;
      write(isTaken ? contents.replace(`"name": "${name}"`, `"name": "my_${name}"`) : contents);
    } catch ({ message }) {
      problem(message);
    }
  });
}

/** Selects the line that a message begins with, as in "line 7: ...". */
function showLine(text, message) {
  const [, line] = message.match(/^line (\d+): /) ?? [];
  if (!line) return;
  const lines = text.value.split("\n");
  const from = lines.slice(0, line - 1).join("\n").length + (line > 1 ? 1 : 0);
  text.focus();
  text.setSelectionRange(from, from + (lines[line - 1] ?? "").length);
  // Chrome does not bring what is selected into view.
  text.scrollTop = ((line - 1) / lines.length) * text.scrollHeight - text.clientHeight / 2;
  find("#own-use").scrollIntoView({ block: "nearest" });
}

/** The name in the text of a sound file, if it has one that a file can have too. */
function nameIn(text) {
  try {
    return String(JSON.parse(text).name).match(/^\w{1,20}$/)?.[0];
  } catch {
    return undefined;
  }
}
