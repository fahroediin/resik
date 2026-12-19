import type { Tone } from "../components/Status";
import type { OptimizeAction, Optimized, OptimizeStatus, Trim } from "./api";
import type { Key } from "./i18n";

export function trimState({ supported, enabled, automatic }: Trim): { tone: Tone; text: Key } {
  if (supported === false) return { tone: "muted", text: "trimUnsupported" };
  if (enabled === false) return { tone: "warn", text: "trimOff" };
  if (automatic) return { tone: "ok", text: "trimAuto" };
  if (automatic === false) return { tone: "warn", text: "trimManual" };
  if (enabled) return { tone: "ok", text: "trimOn" };
  return { tone: "muted", text: "trimUnknown" };
}

export const canTrim = ({ supported, enabled }: Trim) => supported !== false && enabled !== false;

type Step = { action: OptimizeAction; label: Key };
type State = NonNullable<OptimizeStatus["hibernation"]>["state"];

/** Every state offers a way back. */
export const HIBERNATION: Record<State, { text: Key; note: Key; steps: Step[] }> = {
  full: {
    text: "hibernationFull",
    note: "hibernationFullNote",
    steps: [
      { action: "hibernate-reduced", label: "shrink" },
      { action: "hibernate-off", label: "turnOff" },
    ],
  },
  reduced: {
    text: "hibernationReduced",
    note: "hibernationReducedNote",
    steps: [
      { action: "hibernate-full", label: "backToFull" },
      { action: "hibernate-off", label: "turnOff" },
    ],
  },
  off: {
    text: "hibernationOff",
    note: "hibernationOffNote",
    steps: [{ action: "hibernate-full", label: "turnOn" }],
  },
};

/** Asked before the action; the others can go straight to the admin prompt. */
export const ASK: Partial<Record<OptimizeAction, { title: Key; text: Key; action: Key }>> = {
  "component-cleanup": { title: "componentsAsk", text: "componentsAskText", action: "clean" },
  "hibernate-reduced": { title: "shrinkAsk", text: "shrinkAskText", action: "shrink" },
  "hibernate-off": { title: "hibernateOffAsk", text: "hibernateOffAskText", action: "turnOff" },
};

const NOTICEABLE = 50 * 1024 ** 2;

/** Other programs write to the disk too, so a small difference says nothing. */
export function freeChange({ freeBefore, freeAfter }: Optimized): "same" | "changed" | null {
  if (freeBefore === null || freeAfter === null) return null;
  return Math.abs(freeAfter - freeBefore) < NOTICEABLE ? "same" : "changed";
}
