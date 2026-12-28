// The parts of the console that need no browser.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { Engine } from "../engine.js";
import { dialAt, makeKnob } from "../knob.js";
import { HERTZ_PER_SLICE, SLICES, bandLevels, findTrigger } from "../meters.js";
import { FIRST_SOUND, ownSound } from "../own.js";
import {
  MASTER,
  SOUNDS,
  changeCommand,
  firstState,
  linkFor,
  masterCommand,
  placeSettings,
  pythonFor,
  startCommands,
  stateFromLink,
} from "../sounds.js";

const bytes = readFileSync(new URL("../dist/timbrel.wasm", import.meta.url));

test("the engine accepts every sound and setting on the console", () => {
  const state = firstState();
  for (const sound of state.sounds) sound.on = true;
  const engine = new Engine(bytes, state.seed);
  for (const command of startCommands(state)) engine.send(command);
  for (const { kind, layer } of state.sounds) {
    for (const { name, toValue = (dial) => dial } of [...kind.settings, ...placeSettings(kind)]) {
      for (const dial of [0, 0.5, 1]) engine.send(changeCommand(layer, name, toValue(dial)));
      engine.render();
    }
  }
  for (const { name, toValue = (dial) => dial } of MASTER) {
    for (const dial of [0, 0.5, 1]) engine.send(masterCommand(name, toValue(dial)));
  }
});

test("each dial has the range that its sound file gives", () => {
  for (const { name, settings, hasLoop = true } of SOUNDS) {
    const file = JSON.parse(readFileSync(new URL(`../dist/sounds/${name}.json`, import.meta.url), "utf8"));
    const ranges = settings.map(({ name, range = [0, 1] }) => [name, ...range]);
    const expected = Object.entries(file.settings ?? {}).map(([name, { from, to }]) => [name, from, to]);
    assert.deepEqual(ranges, [...expected, ["level", 0, 1]], name);
    assert.equal(file.loop ?? true, hasLoop, name);
  }
});

test("a sound file of your own gets a dial for each setting, and lines in the Python", () => {
  const own = ownSound(FIRST_SOUND);
  assert.deepEqual(own.settings.map(({ label, ends }) => [label, ...ends]), [
    ["Hum", "40", "120"],
    ["Rattle", "0", "1"],
    ["Volume", "Off", "Full"],
  ]);
  const [hum] = own.settings;
  assert.deepEqual([hum.toDial(60), hum.toValue(0.25), hum.toValue(1 / 3)], [0.25, 60, 66.67]);

  const state = firstState(own);
  state.sounds[0].on = false;
  state.sounds.at(-1).on = true;
  assert.equal(
    pythonFor(state),
    `from pathlib import Path

from timbrel import Engine

engine = Engine(seed=7)
engine.add_sound(Path("old_fridge.json").read_bytes())
engine.start(15, "old_fridge", hum=60, rattle=0.4, level=0.5)
sound = engine.render(seconds=10)
sound.save("timbrel.wav")`,
  );
  assert.equal(linkFor(state), "#v=1&seed=7", "a link has no room for the file");
  assert.throws(() => ownSound(FIRST_SOUND.replace("old_fridge", "rain")), /there is a box for rain already/);
});

test("each sound has every place dial once", () => {
  for (const kind of SOUNDS) {
    const { name: sound, settings } = kind;
    const names = [...settings, ...placeSettings(kind)].map(({ name }) => name);
    const places = ["pan", "distance", "echo", ...(sound === "tone" ? [] : ["loop"])];
    for (const dial of places) {
      assert.equal(names.filter((name) => name === dial).length, 1, `${dial} of ${sound}`);
    }
  }
});

test("moving a sound or the whole mix adds a line to the Python, and a word to the link", () => {
  const state = firstState();
  state.master.volume = 0.7;
  state.master.space = 0.9;
  state.sounds[0].place.pan = -0.4;
  state.sounds[3].on = true;
  state.sounds[3].place.echo = 0.5;
  state.sounds[1].place.pan = 1;
  assert.equal(
    pythonFor(state),
    `from timbrel import Engine

engine = Engine(seed=7)
engine.set_volume(0.7)
engine.set_space(0.9)
engine.start(0, "rain", intensity=0.45, distance=0.1, level=0.8)
engine.set(0, "pan", -0.4)
engine.start(3, "crickets", count=12, temperature=20, level=0.4)
engine.set(3, "echo", 0.5)
sound = engine.render(seconds=10)
sound.save("timbrel.wav")`,
  );
  const link = linkFor(state);
  assert.match(link, /^#v=1&seed=7&volume=0\.7&space=0\.9&rain\..*&rain\.pan=-0\.4&crickets\..*&crickets\.echo=0\.5$/);
  state.sounds[1].place.pan = 0;
  assert.deepEqual(stateFromLink(link), state, "all but the sound that was off");
});

test("a dial shows the value it was given", () => {
  for (const { settings } of SOUNDS) {
    for (const { value, toValue, toDial } of settings) {
      // Dials move in hundredths.
      if (toDial) assert.equal(toValue(Math.round(toDial(value) * 100) / 100), value);
    }
  }
});

test("a dial moves its own setting on its own layer", () => {
  assert.deepEqual(changeCommand(2, "hertz", 440), {
    do: "set",
    layer: 2,
    setting: "hertz",
    value: 440,
  });
  assert.deepEqual(changeCommand(1, "level", 0.3), { do: "set_level", layer: 1, level: 0.3 });
});

test("the Python matches the switches", () => {
  const state = firstState();
  assert.equal(
    pythonFor(state),
    `from timbrel import Engine

engine = Engine(seed=7)
engine.start(0, "rain", intensity=0.45, distance=0.1, level=0.8)
sound = engine.render(seconds=10)
sound.save("timbrel.wav")`,
  );
  state.sounds[0].on = false;
  assert.match(pythonFor(state), /# Switch a sound on/);
  state.sounds[2].on = true;
  assert.match(pythonFor(state), /engine\.start\(2, "tone", hertz=224, level=0\.15\)/);
});

test("the spectrum puts a tone in the right band", () => {
  const slices = new Float32Array(SLICES).fill(-Infinity);
  assert.ok(bandLevels(slices).every((level) => level === -Infinity), "silence is silent");
  slices[Math.round(1_000 / HERTZ_PER_SLICE)] = -20;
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

test("a link brings back the same settings", () => {
  const state = firstState();
  state.seed = 99;
  state.sounds[0].settings.intensity = 0.72;
  state.sounds[2].on = true;
  state.sounds[2].settings.hertz = 3_520;
  assert.equal(
    linkFor(state),
    "#v=1&seed=99&rain.intensity=0.72&rain.distance=0.1&rain.level=0.8&tone.hertz=3520&tone.level=0.15",
  );
  assert.deepEqual(stateFromLink(linkFor(state)), state);
});

test("a link from before the key and scale moved still has them", () => {
  const { master, sounds } = stateFromLink("#v=1&seed=7&drone.key=9&drone.warmth=0.4&chimes.pace=0.3&chimes.scale=1");
  assert.deepEqual([master.key, master.scale], [9, 1]);
  assert.deepEqual(sounds.filter(({ on }) => on).map(({ kind }) => kind.name), ["drone", "chimes"]);
  for (const [link, name] of [["#v=1&drone.key=2", "drone"], ["#v=1&chimes.scale=1", "chimes"]]) {
    const playing = stateFromLink(link).sounds.filter(({ on }) => on);
    assert.deepEqual(playing.map(({ kind }) => kind.name), [name], link);
  }
  assert.equal(stateFromLink("#v=1&key=3&drone.key=9").master.key, 3, "the newer one wins");
  assert.equal(stateFromLink("#v=1&key=5.6").master.key, 6, "between two notes is out of tune");
});

test("the engine starts in the key and scale that the console shows", () => {
  const render = (commands) => {
    const engine = new Engine(bytes, 7);
    for (const command of commands) engine.send(command);
    return Array.from({ length: 750 }, () => (engine.render(), [...engine.left])).flat();
  };
  const strings = { do: "start", layer: 0, sound: "strings", tune: 0, tempo: 200, melody: 1, touch: 0, timing: 0, level: 1 };
  const { key, scale } = firstState().master;
  const usual = render([strings]);
  assert.deepEqual(render([masterCommand("key", key), masterCommand("scale", scale), strings]), usual);
  assert.notDeepEqual(render([masterCommand("key", key + 1), strings]), usual);
});

test("a page with no link, or someone else's, starts as usual", () => {
  for (const link of ["", "#", "#python-title", "#rain.level=1"]) {
    assert.deepEqual(stateFromLink(link), firstState());
  }
});

test("a hostile link cannot leave the allowed ranges", () => {
  const engine = new Engine(bytes, 7);
  const values = ["1e999", "-1e999", "-5", "NaN", "", "0x10", "loud", "1,5", "%00", "9".repeat(400)];
  for (const value of values) {
    const words = SOUNDS.flatMap((kind) =>
      [...kind.settings, ...placeSettings(kind)].map((setting) => `${kind.name}.${setting.name}=${value}`),
    );
    words.push(...MASTER.map(({ name }) => `${name}=${value}`));
    const state = stateFromLink(`#v=2&seed=${value}&__proto__.level=1&whale.level=1&${words.join("&")}`);
    assert.ok(state.sounds.every(({ on }) => on));
    for (const command of startCommands(state)) engine.send(command);
    new Engine(bytes, state.seed);
  }
  for (const blank of ["", "+", "x"]) assert.equal(stateFromLink(`#v=1&seed=${blank}`).seed, 7);
  assert.equal(stateFromLink("#v=1&rain.level=7").sounds[0].settings.level, 1);
});

test("one finger turns a knob, up or right for more, and the middle does nothing", () => {
  const input = Object.assign(new EventTarget(), { value: 0.5, focus() {} });
  Object.defineProperty(input, "valueAsNumber", { get: () => input.value });
  let turn;
  const knob = Object.assign(new EventTarget(), {
    style: { setProperty: (_name, value) => (turn = Number.parseFloat(value)) },
    setPointerCapture() {},
    getBoundingClientRect: () => ({ left: 0, top: 0, width: 80, height: 80 }),
  });
  makeKnob(knob, input);
  const point = (type, pointerId, clientX, clientY) =>
    knob.dispatchEvent(
      Object.assign(new Event(type), { button: 0, pointerId, clientX, clientY }),
    );

  point("pointerdown", 1, 40, 40);
  point("pointerup", 1, 40, 40);
  point("lostpointercapture", 1, 40, 40);
  assert.equal(input.value, 0.5, "a tap in the middle");

  point("pointerdown", 1, 40, 40);
  point("pointermove", 1, 62, 18);
  point("pointerdown", 2, 0, 0);
  point("pointermove", 2, 0, 200);
  assert.ok(Math.abs(input.value - 0.7) < 1e-9);
  assert.ok(turn > 0);
  point("lostpointercapture", 1, 62, 18);
  point("pointermove", 1, 40, 200);
  assert.ok(Math.abs(input.value - 0.7) < 1e-9, "after letting go");

  point("pointerdown", 1, 40, 40);
  point("pointermove", 1, 40, 20);
  point("pointercancel", 1, 40, 20);
  assert.ok(Math.abs(input.value - 0.7) < 1e-9, "when the finger was scrolling the page");
});
