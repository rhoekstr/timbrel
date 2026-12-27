// Turns a range input into a knob. The input stays, so keys and screen readers work as ever.

/** A knob turns from 7 o'clock to 5 o'clock, this many degrees either side of the top. */
const SWEEP = 135;
/** How far to drag from one end of the scale to the other, in pixels. */
const DRAG_LENGTH = 220;
/** A press that moves less than this is a tap. */
const TAP_LENGTH = 5;

/** The dial, from 0 to 1, that points at a spot this far right of and below the middle. */
export function dialAt(right, down) {
  const degrees = (Math.atan2(right, -down) * 180) / Math.PI;
  return Math.min(Math.max((degrees + SWEEP) / (2 * SWEEP), 0), 1);
}

/** Drag up or right to turn it up, or tap where it should point. */
export function makeKnob(knob, input) {
  const showTurn = () => knob.style.setProperty("--turn", `${(2 * input.value - 1) * SWEEP}deg`);
  const turnTo = (dial) => {
    input.value = dial;
    input.dispatchEvent(new Event("input"));
  };
  input.addEventListener("input", showTurn);
  showTurn();

  /** The one finger that is turning it. Others are ignored, or it would jump between them. */
  let press;
  knob.addEventListener("pointerdown", (event) => {
    if (event.button !== 0 || press) return;
    // Stops the browser from moving the hidden slider underneath.
    event.preventDefault();
    input.focus({ focusVisible: false, preventScroll: true });
    knob.setPointerCapture(event.pointerId);
    press = {
      id: event.pointerId,
      x: event.clientX,
      y: event.clientY,
      dial: input.valueAsNumber,
      isTap: true,
    };
  });
  knob.addEventListener("pointermove", (event) => {
    if (event.pointerId !== press?.id) return;
    const travel = event.clientX - press.x - (event.clientY - press.y);
    if (Math.hypot(event.clientX - press.x, event.clientY - press.y) > TAP_LENGTH) press.isTap = false;
    if (!press.isTap) turnTo(press.dial + travel / DRAG_LENGTH);
  });
  knob.addEventListener("pointerup", (event) => {
    if (event.pointerId !== press?.id || !press.isTap) return;
    const { left, top, width, height } = knob.getBoundingClientRect();
    const right = event.clientX - left - width / 2;
    const down = event.clientY - top - height / 2;
    // The middle points nowhere, and a pixel there would decide between low and high.
    if (Math.hypot(right, down) > width / 6) turnTo(dialAt(right, down));
  });
  // The finger turned out to be scrolling the page, so undo what it did on the way.
  knob.addEventListener("pointercancel", (event) => {
    if (event.pointerId === press?.id) turnTo(press.dial);
  });
  // This follows every press, however it ends.
  knob.addEventListener("lostpointercapture", (event) => {
    if (event.pointerId === press?.id) press = undefined;
  });
}
