// The two screens on the console. Both only look at the sound. Neither changes it.

import { SAMPLE_RATE } from "./engine.js";

/** The analyser splits the sound into this many slices, evenly spaced in hertz. */
export const SLICES = 2048;
export const HERTZ_PER_SLICE = SAMPLE_RATE / 2 / SLICES;

const BANDS = 20;
const LOWEST_HERTZ = 40;
const HIGHEST_HERTZ = 18_000;
const LIGHTS = 16;
const DECIBELS_PER_LIGHT = 4;
/** The level that lights a whole column. */
const TOP_DECIBELS = -28;
/** How far a peak marker falls each second, in lights. */
const PEAK_FALL = 7;
/** How far a bar falls each second, in lights. */
const BAR_FALL = 40;

/** How many of the latest samples the scope looks at. */
const WAVE = 2048;
/**
 * How many the lamps look at, a third of a second. The page looks four times a second for
 * people who ask for less movement, and no peak may slip through in between.
 */
const EAR = 16_384;
/** How many samples cross the scope. */
const SHOWN = 1024;
/** The most a quiet sound is magnified. */
const MAX_ZOOM = 12;

/** The quietest peak that counts as a sound, about 60 decibels below full. */
const SOUNDING = 0.001;
/** A peak above this, in either ear, has reached 0.891, where the engine holds the mix back. */
const HOT = 0.89;
/** How long a lamp stays lit after a peak, in milliseconds, so that it can be seen. */
const LAMP_TIME = 700;

/**
 * Listens to an audio node on behalf of the screens and lamps. An analyser hears the average
 * of both ears, which hides one that is too loud, so each ear has its own as well.
 */
export function createAnalysers(output) {
  const { context } = output;
  const both = new AnalyserNode(context, { fftSize: 2 * SLICES, smoothingTimeConstant: 0.6 });
  output.connect(both);
  const splitter = new ChannelSplitterNode(context, { numberOfOutputs: 2 });
  output.connect(splitter);
  const ears = [0, 1].map((ear) => {
    const analyser = new AnalyserNode(context, { fftSize: EAR });
    splitter.connect(analyser, ear);
    return analyser;
  });
  return { both, ears };
}

/** The furthest the wave gets from zero. A sample that is not a number counts as silence. */
function peakOf(wave) {
  return wave.reduce((most, sample) => Math.max(most, Math.abs(sample) || 0), 0);
}

/** The loudness of each band in decibels. Each one is an equal step for the ear. */
export function bandLevels(slices) {
  const ratio = (HIGHEST_HERTZ / LOWEST_HERTZ) ** (1 / BANDS);
  return Array.from({ length: BANDS }, (_, band) => {
    const from = Math.round((LOWEST_HERTZ * ratio ** band) / HERTZ_PER_SLICE);
    const to = Math.round((LOWEST_HERTZ * ratio ** (band + 1)) / HERTZ_PER_SLICE);
    let power = 0;
    for (let slice = from; slice < to; slice++) power += 10 ** (slices[slice] / 10);
    return 10 * Math.log10(power);
  });
}

/** Where to start drawing so that a steady tone stands still: the first upward crossing. */
export function findTrigger(wave, latest) {
  for (let index = 1; index < latest; index++) {
    if (wave[index - 1] < 0 && wave[index] >= 0) return index;
  }
  return 0;
}

/**
 * Draws both screens until the page closes. `getView` gives the analysers to listen
 * to, or none if all is silent, and how the two switches under the screens are set.
 * `showLamps` hears whether there is a sound and whether the engine is holding it back.
 */
export function runMeters(scope, spectrum, getView, showLamps) {
  const wave = new Float32Array(WAVE);
  const heard = new Float32Array(EAR);
  const slices = new Float32Array(SLICES);
  const heights = new Float32Array(BANDS);
  const peaks = new Float32Array(BANDS);
  let zoom = 1;
  let [lastSound, lastHot] = [-Infinity, -Infinity];
  let wasStill = false;
  let before = performance.now();
  // Fewer updates for people who ask for less movement.
  const lessMotion = matchMedia("(prefers-reduced-motion: reduce)");

  function draw(now) {
    requestAnimationFrame(draw);
    if (lessMotion.matches && now - before < 250) return;
    const seconds = Math.min(now - before, 500) / 1000;
    before = now;

    const { analysers, holdWave, showPeaks } = getView();
    // Once everything has faded and the lamps are out, the picture stays as it is, which saves battery.
    const isStill = !analysers && !holdWave && peaks.every((peak) => peak === 0) && now - lastSound > LAMP_TIME;
    if (isStill && wasStill && fits(scope) && fits(spectrum)) return;
    wasStill = isStill;
    let loudestEar = 0;
    if (analysers) {
      for (const ear of analysers.ears) {
        ear.getFloatTimeDomainData(heard);
        loudestEar = Math.max(loudestEar, peakOf(heard));
      }
      analysers.both.getFloatTimeDomainData(wave);
      analysers.both.getFloatFrequencyData(slices);
    } else {
      wave.fill(0);
      slices.fill(-Infinity);
    }
    if (loudestEar > SOUNDING) lastSound = now;
    if (loudestEar > HOT) lastHot = now;
    showLamps({ isSounding: now - lastSound < LAMP_TIME, isHot: now - lastHot < LAMP_TIME });
    const loudest = peakOf(wave);
    // Quiet sounds are magnified, slowly enough that single drops still stand out.
    zoom += (Math.min(0.8 / Math.max(loudest, 1e-6), MAX_ZOOM) - zoom) * Math.min(1, seconds * 1.5);
    if (!holdWave) drawScope(scope, wave, Math.min(zoom, 0.95 / Math.max(loudest, 1e-6)));

    for (const [band, level] of bandLevels(slices).entries()) {
      const height = Math.min(Math.max(LIGHTS + (level - TOP_DECIBELS) / DECIBELS_PER_LIGHT, 0), LIGHTS);
      heights[band] = Math.max(height, heights[band] - seconds * BAR_FALL);
      peaks[band] = Math.max(heights[band], peaks[band] - seconds * PEAK_FALL);
    }
    drawSpectrum(spectrum, heights, showPeaks ? peaks : heights);
  }
  requestAnimationFrame(draw);
}

/** The size of the canvas in the screen's real pixels. */
function realSize({ clientWidth, clientHeight }) {
  const [width, height] = [clientWidth, clientHeight].map((side) => Math.round(side * devicePixelRatio));
  return { width, height };
}

function fits(canvas) {
  const { width, height } = realSize(canvas);
  return canvas.width === width && canvas.height === height;
}

/** Matches the canvas to its real size, and clears it. */
function prepare(canvas) {
  if (!fits(canvas)) Object.assign(canvas, realSize(canvas));
  const scale = devicePixelRatio;
  const pen = canvas.getContext("2d");
  pen.setTransform(scale, 0, 0, scale, 0, 0);
  pen.clearRect(0, 0, canvas.clientWidth, canvas.clientHeight);
  return { pen, width: canvas.clientWidth, height: canvas.clientHeight };
}

function drawScope(canvas, wave, zoom) {
  const { pen, width, height } = prepare(canvas);
  const { grid, beam } = colorsOf(canvas);

  pen.strokeStyle = grid;
  pen.lineWidth = 1;
  pen.beginPath();
  for (let column = 1; column < 8; column++) {
    const x = Math.round((column * width) / 8) + 0.5;
    pen.moveTo(x, 0);
    pen.lineTo(x, height);
  }
  for (let row = 1; row < 4; row++) {
    const y = Math.round((row * height) / 4) + 0.5;
    pen.moveTo(0, y);
    pen.lineTo(width, y);
  }
  pen.stroke();

  const start = findTrigger(wave, wave.length - SHOWN);
  pen.beginPath();
  for (let index = 0; index < SHOWN; index++) {
    pen.lineTo((index / (SHOWN - 1)) * width, (0.5 - 0.5 * zoom * wave[start + index]) * height);
  }
  pen.lineJoin = "round";
  pen.strokeStyle = beam;
  // A wide faint line under a thin bright one looks like glowing phosphor.
  for (const [lineWidth, alpha] of [[6, 0.18], [1.5, 1]]) {
    pen.lineWidth = lineWidth;
    pen.globalAlpha = alpha;
    pen.stroke();
  }
  pen.globalAlpha = 1;
}

function drawSpectrum(canvas, heights, peaks) {
  const { pen, width, height } = prepare(canvas);
  const { low, middle, high } = colorsOf(canvas);
  const [column, row] = [width / BANDS, height / LIGHTS];
  for (let band = 0; band < BANDS; band++) {
    const lit = Math.round(heights[band]);
    const peak = Math.round(peaks[band]) - 1;
    for (let light = 0; light < LIGHTS; light++) {
      pen.fillStyle = light >= LIGHTS - 3 ? high : light >= LIGHTS - 6 ? middle : low;
      pen.globalAlpha = light < lit || light === peak ? 1 : 0.13;
      pen.fillRect(band * column + 1, height - (light + 1) * row + 1, column - 2, row - 2);
    }
  }
}

/** The style sheet holds every color, as custom properties on the canvas. */
function colorsOf(canvas) {
  const style = getComputedStyle(canvas);
  const names = ["grid", "beam", "low", "middle", "high"];
  return Object.fromEntries(names.map((name) => [name, style.getPropertyValue(`--${name}`)]));
}
