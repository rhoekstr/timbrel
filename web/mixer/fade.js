// The sleep timer. It runs on the audio clock, so a sleeping page cannot make it late or rough.

/** How long the last fade takes, in seconds. */
const FADE = 60;
/** How long the sound takes to come back from a fade or a phone call, in seconds. */
const RETURN = 2;
/** Far below anything a person can hear. An exponential fade cannot end at 0 itself. */
const SILENCE = 1e-4;

/**
 * Puts a volume of its own after `output`, the last thing before the speakers.
 * `set` starts the timer afresh, and 0 minutes means never. `onSilent` is called at the end.
 */
export function fadeOut(output, onSilent) {
  const { context } = output;
  const volume = new GainNode(context);
  /** Brings the sound back gently after something took the speakers away. */
  const comeback = new GainNode(context);
  output.disconnect();
  output.connect(volume).connect(comeback).connect(context.destination);
  context.addEventListener("statechange", () => {
    if (context.state === "running") return;
    // The audio clock stands still until the speakers are back, and so does this.
    const now = context.currentTime;
    comeback.gain.cancelScheduledValues(now);
    comeback.gain.setValueAtTime(0, now);
    comeback.gain.linearRampToValueAtTime(1, now + RETURN);
  });
  /** When silence comes, in seconds on the audio clock, or undefined without a timer. */
  let end;
  /** The same moment on the clock on the wall, which goes on during a phone call. */
  let wallEnd;
  /** A silent sound, whose end tells the page that the time has come. */
  let alarm;

  return {
    set(minutes) {
      alarm?.stop();
      alarm = end = wallEnd = undefined;
      const now = context.currentTime;
      const { gain } = volume;
      const before = gain.value;
      gain.cancelScheduledValues(now);
      gain.setValueAtTime(before, now);
      gain.linearRampToValueAtTime(1, now + RETURN);
      if (minutes === 0) return;
      end = now + minutes * 60;
      wallEnd = Date.now() + minutes * 60_000;
      gain.setValueAtTime(1, end - FADE);
      gain.exponentialRampToValueAtTime(SILENCE, end);
      gain.setValueAtTime(0, end);
      alarm = new ConstantSourceNode(context, { offset: 0 });
      const mine = alarm;
      alarm.onended = () => alarm === mine && onSilent();
      alarm.connect(context.destination);
      alarm.start();
      alarm.stop(end);
    },
    /** Whether silence was due while something else had the speakers. */
    isOverdue: () => wallEnd !== undefined && Date.now() > wallEnd,
    /** How long until silence, or undefined without a timer. */
    minutesLeft: () => end && (end - context.currentTime) / 60,
  };
}
