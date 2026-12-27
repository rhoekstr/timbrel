// The parts of the console that need no browser.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { Engine } from "../engine.js";
import { dialAt } from "../knob.js";
import { bandLevels, findTrigger } from "../meters.js";
import { SOUNDS, changeCommand, firstState, pythonFor, startCommands } from "../sounds.js";

const bytes = readFileSync(new URL("../dist/timbrel.wasm", import.meta.url));

test("the engine accepts every sound and setting on the console", () => {
  const state = firstState();
  for (const sound of state.sounds) sound.on = true;
  const engine = new Engine(bytes, state.seed);
  for (const command of startCommands(state)) engine.send(command);
  for (const [layer, { settings }] of SOUNDS.entries()) {
    for (const { name, toValue = (dial) => dial } of settings) {
      for (const dial of [0, 0.5, 1]) engine.send(changeCommand(layer, name, toValue(dial)));
    }
  }
});

test("a dial shows the value it was given", () => {
  for (const { settings } of SOUNDS) {
    for (const { value, toValue, toDial } of settings) {
      if (toDial) assert.equal(toValue(toDial(value)), value);
    }
  }
});

test("the Python matches the switches", () => {
  const state = firstState();
  assert.equal(
    pythonFor(state),
    `from timbrel import Engine

engine = Engine(seed=7)
engine.start_rain(0, intensity=0.45, distance=0.1, level=0.8)
engine.render(seconds=10).save("timbrel.wav")`,
  );
  state.sounds[0].on = false;
  assert.match(pythonFor(state), /# Switch a sound on/);
  state.sounds[2].on = true;
  assert.match(pythonFor(state), /engine\.start_tone\(2, hertz=220, level=0\.15\)/);
});

test("the spectrum puts a tone in the right band", () => {
  const slices = new Float32Array(2048).fill(-Infinity);
  assert.ok(bandLevels(slices).every((level) => level === -Infinity), "silence is silent");
  slices[Math.round(1_000 / (24_000 / 2_048))] = -20;
  const levels = bandLevels(slices);
  const lit = levels.flatMap((level, band) => (level > -100 ? [band] : []));
  assert.deepEqual(lit, [10]);
  assert.ok(Math.abs(levels[10] + 20) < 1e-6);
});

test("the scope starts where the wave rises through zero", () => {
  assert.equal(findTrigger([1, 0.5, -0.5, -0.1, 0.2, 1], 6), 4);
  assert.equal(findTrigger([1, 1, 1], 3), 0);
});

test("a tapped knob points at the tap", () => {
  assert.equal(dialAt(0, -10), 0.5);
  assert.equal(dialAt(-10, 10), 0);
  assert.equal(dialAt(10, 10), 1);
  assert.ok(Math.abs(dialAt(10, 0) - 5 / 6) < 1e-9);
  assert.equal(dialAt(-1, 10), 0, "below the scale, the nearer end wins");
});
