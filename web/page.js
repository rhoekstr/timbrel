import { matchesGolden, measureSpeed } from "./checks.js";
import { fetchBytes, Timbrel } from "./timbrel.js";

const problem = document.querySelector("#problem");
const showProblem = (message) => {
  problem.textContent = message;
};

/** The speakers open on the first tap and stay open. */
let opening;
function openSpeakers() {
  opening ??= Timbrel.start({ onProblem: showProblem }).catch((error) => {
    opening = undefined;
    throw error;
  });
  return opening;
}

for (const [layer, row] of document.querySelectorAll(".sound").entries()) {
  const button = row.querySelector("button");
  const slider = row.querySelector("input");
  const isOn = () => button.getAttribute("aria-pressed") === "true";
  const start =
    button.dataset.sound === "tone"
      ? { do: "start_tone", layer, hertz: 220 }
      : { do: "start_noise", layer };

  button.addEventListener("click", async () => {
    try {
      const timbrel = await openSpeakers();
      const turnOn = !isOn();
      timbrel.send(turnOn ? { ...start, level: slider.valueAsNumber } : { do: "stop", layer });
      button.setAttribute("aria-pressed", String(turnOn));
      showProblem("");
    } catch (error) {
      showProblem(`Could not start the sound: ${error.message}`);
    }
  });

  slider.addEventListener("input", async () => {
    if (isOn()) (await opening).send({ do: "set_level", layer, level: slider.valueAsNumber });
  });
}

const run = document.querySelector("#run");
const results = document.querySelector("#results");

function showResults(rows) {
  results.replaceChildren(
    ...rows.flatMap(([name, value]) => {
      const [term, detail] = [document.createElement("dt"), document.createElement("dd")];
      term.textContent = name;
      detail.textContent = value;
      return [term, detail];
    }),
  );
}

run.addEventListener("click", async () => {
  run.disabled = true;
  try {
    const [bytes, golden] = await Promise.all([
      fetchBytes("timbrel.wasm"),
      fetch("plumbing.json").then((response) => response.json()),
    ]);
    const matches = await matchesGolden(bytes, golden);
    const speed = measureSpeed(bytes);
    showResults([
      ["Identical sound", matches ? "Yes" : "No, this is a bug"],
      ["Average block", `${speed.average.toFixed(4)} ms of 2.67`],
      ["Slowest block", `${speed.slowest.toFixed(2)} ms of 2.67`],
      ["Clock precision", `${speed.clockStep.toFixed(3)} ms`],
    ]);
  } catch (error) {
    showResults([["Problem", error.message]]);
  } finally {
    run.disabled = false;
  }
});
