// Play and Stop, for any page. It keeps them right however slowly the speakers open.
import { SOUNDS, masterCommand } from "./sounds.js";
import { startTimbrel } from "./timbrel.js";

/** How long the engine takes to fade out its sounds, in milliseconds. */
const FADE_TIME = 1_500;
/** Long enough after that to turn down an echo that is still going, in milliseconds. */
const ECHO_FADE_TIME = 150;
/** How long the speakers may take to open before the page says so, in milliseconds. */
const SLOW_START = 5_000;

/**
 * `onChange` is called when it starts, before the speakers are open, and when it stops.
 * `onProblem` hears what went wrong, or "" once it no longer matters. `onClosed` gets the same
 * object that `play` gave, once its sounds have faded out and it is of no more use.
 *
 * @param {{onChange: () => void, onProblem: (message: string) => void,
 *   onClosed?: (timbrel: object) => void}} options
 */
export function createPlayer({ onChange, onProblem, onClosed = () => {} }) {
  /** What is playing now, as a promise, because the speakers take a moment to open. */
  let playing;
  const change = (next) => {
    playing = next;
    onChange();
  };
  const sayWhy = (error) => onProblem(`Could not start the sound: ${error.message}`);
  // If the speakers did not open, `play` has already said why.
  const whenOpen = (opening) => opening?.catch(() => undefined);

  /**
   * Starts a new engine and gives what `startTimbrel` gave. If one is already playing, this only
   * wakes it, after a phone call for example. Gives nothing then, or if it failed or was stopped.
   */
  async function play(seed, commands) {
    onProblem("");
    if (playing) {
      await (await whenOpen(playing))?.resume().catch(sayWhy);
      return undefined;
    }
    const opening = startTimbrel({
      seed,
      commands,
      onProblem,
      onEnd: () => playing === opening && stop(),
    });
    change(opening);
    const slow = setTimeout(() => {
      if (playing === opening) onProblem("Still opening the speakers. If you hear nothing soon, stop and play again.");
    }, SLOW_START);
    try {
      const timbrel = await opening;
      if (playing !== opening) return undefined;
      onProblem("");
      return timbrel;
    } catch (error) {
      if (playing === opening) {
        change(undefined);
        sayWhy(error);
      }
      return undefined;
    } finally {
      clearTimeout(slow);
    }
  }

  /** Fades everything out, and then closes the speakers. */
  async function stop() {
    // Off at once, even if the speakers are still opening, so `play` can always start afresh.
    const opening = playing;
    change(undefined);
    const timbrel = await whenOpen(opening);
    if (!timbrel) return;
    for (const layer of SOUNDS.keys()) timbrel.send({ do: "stop", layer });
    setTimeout(() => {
      timbrel.send(masterCommand("volume", 0));
      // Counted from here. If a busy page runs late, the echo still gets its whole fade.
      setTimeout(() => {
        timbrel.close();
        onClosed(timbrel);
      }, ECHO_FADE_TIME);
    }, FADE_TIME);
  }

  return {
    play,
    stop,
    get isPlaying() {
      return Boolean(playing);
    },
    /** Passes commands to the engine, if it is playing. */
    async send(...commands) {
      const timbrel = await whenOpen(playing);
      commands.forEach((command) => timbrel?.send(command));
    },
  };
}
