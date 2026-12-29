// The text of your own sound: writing it, keeping it, and saying which line is wrong.
import { MAX_FILE_BYTES } from "./engine.js";
import { FIRST_SOUND, ownSound } from "./own.js";
import { SOUNDS, fileName } from "./sounds.js";
import { fetchBytes } from "./timbrel.js";

const find = (selector) => document.querySelector(selector);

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
  const start = find("#own-start");
  let lastWritten = "";
  /** Which of our sounds that was, or nothing if it is another. */
  let lastName = "";
  /** Names the sound in the box, until it changes. Then any can be picked, also the same again. */
  const showStart = () => (start.value = text.value === lastWritten ? lastName : "");
  const write = (contents, name = "") => {
    lastWritten = contents;
    lastName = name;
    text.value = contents;
    store(STORED.draft, contents);
    find("#own-problem").textContent = "";
    showState();
    showStart();
  };
  /** Asks first if that would lose something that was typed. */
  const mayReplace = () =>
    [inUse().file, lastName && lastWritten].includes(text.value) || confirm("This replaces the text in the box, which is not in use yet. Go on?");
  const problem = (words) => (find("#own-problem").textContent = words);

  start.append(
    ...SOUNDS.map(({ name, label }) => Object.assign(document.createElement("option"), { value: name, textContent: label })),
  );
  write(stored(STORED.draft) ?? inUse().file);
  text.addEventListener("input", () => {
    store(STORED.draft, text.value);
    showState();
    showStart();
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
  start.addEventListener("change", async () => {
    const name = start.value;
    try {
      if (!mayReplace()) return;
      const contents = new TextDecoder().decode(await fetchBytes(`sounds/${name}.json`));
      // Someone may have picked another meanwhile.
      if (start.value !== name) return;
      // Its name has a box already.
      write(contents.replace(`"name": "${name}"`, `"name": "my_${name}"`), name);
    } catch ({ message }) {
      problem(message);
    } finally {
      if (start.value === name) showStart();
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
