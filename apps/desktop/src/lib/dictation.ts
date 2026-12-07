// Dictation into a chat or lesson box: one at a time, into the box it started in. The speech is
// written down on this computer piece by piece while the learner keeps talking, and each piece goes
// in at the box's cursor. Nothing is sent.
import { useCallback, useEffect, useSyncExternalStore, type RefObject } from "react";
import { dictationStart, dictationStop, type Heard } from "./commands";

interface State {
  /** The box being dictated into. */
  box: HTMLTextAreaElement | null;
  recording: boolean;
  /** From the start until the last piece is written down, which can be after recording stops. */
  running: boolean;
  /** The speech model is being downloaded, the first time dictation runs. */
  downloading: boolean;
  /** Why the last dictation stopped early. */
  problem: string | null;
}

const DOWNLOADING = "Downloading the speech model (730 MB, once)…";

let state: State = { box: null, recording: false, running: false, downloading: false, problem: null };
const listeners = new Set<() => void>();

function set(next: Partial<State>) {
  state = { ...state, ...next };
  for (const listener of listeners) listener();
}

function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

function onHeard(heard: Heard) {
  if (heard.kind === "text") {
    if (state.box?.isConnected) insert(state.box, heard.text);
  } else if (heard.kind === "downloading") set({ downloading: true });
  else if (heard.kind === "downloaded") set({ downloading: false });
  else if (heard.kind === "problem") set({ recording: false, downloading: false, problem: heard.message });
  else set({ recording: false, running: false, downloading: false });
}

/** Starts dictating into `box`, or stops the dictation that's recording. */
async function toggle(box: HTMLTextAreaElement) {
  if (state.recording) {
    set({ recording: false });
    await dictationStop();
    return;
  }
  if (state.running) return;
  set({ box, recording: true, running: true, problem: null });
  try {
    await dictationStart(onHeard);
  } catch (error) {
    set({ recording: false, running: false, problem: String(error) });
  }
}

/** Puts `text` in at the box's cursor, with a space between it and the words around it. */
function insert(box: HTMLTextAreaElement, text: string) {
  const { selectionStart: start, selectionEnd: end, value } = box;
  const left = value.slice(0, start);
  const right = value.slice(end);
  const piece = `${left && !/\s$/.test(left) ? " " : ""}${text}${right && !/^[\s.,!?;:]/.test(right) ? " " : ""}`;
  box.setRangeText(piece, start, end, "end");
  // Tells React the box changed, so the draft keeps the text.
  box.dispatchEvent(new Event("input", { bubbles: true }));
}

/** Dictation into the box `box` points at. */
export interface Dictating {
  recording: boolean;
  /** Another dictation is running, or the last one is still being written down. */
  busy: boolean;
  /** The quiet line above the box: why the last dictation stopped early, or that the model downloads. */
  line: string | null;
  toggle: () => void;
}

export function useDictation(box: RefObject<HTMLTextAreaElement | null>): Dictating {
  const current = useSyncExternalStore(subscribe, () => state);
  // Leaving the box stops a dictation into it.
  useEffect(() => {
    const element = box.current;
    return () => {
      if (state.box === element && state.recording) void toggle(element!);
    };
  }, [box]);
  const toggleBox = useCallback(() => {
    if (box.current) void toggle(box.current);
  }, [box]);
  const mine = current.box !== null && current.box === box.current;
  return {
    recording: mine && current.recording,
    busy: current.running && !(mine && current.recording),
    line: mine ? (current.problem ?? (current.downloading ? DOWNLOADING : null)) : null,
    toggle: toggleBox,
  };
}
