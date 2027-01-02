// Questions a dialog asks the engine about what is being entered, before it
// is stored: whether two ratios are equal, and what a distance
// characteristic looks like. The answers are the engine's; nothing is
// compared or drawn by a rule written here.
import { useEffect, useState } from "react";
import { engine, type DistanceOutline } from "../engine/api";
import type { DistanceSettings } from "../engine/bindings";

/**
 * Whether two ratios are equal by the engine's comparison of ratios (rules,
 * section 11.3). `null` while one of them is not entered or the engine has
 * not answered yet.
 */
export function useRatiosEqual(a: number | null, b: number | null): boolean | null {
  const [answer, setAnswer] = useState<{ a: number; b: number; equal: boolean } | null>(null);
  useEffect(() => {
    if (a === null || b === null) return;
    let current = true;
    engine.ratiosEqual(a, b).then(
      (equal) => {
        if (current) setAnswer({ a, b, equal });
      },
      () => {
        if (current) setAnswer(null);
      },
    );
    return () => {
      current = false;
    };
  }, [a, b]);
  if (a === null || b === null || answer === null || answer.a !== a || answer.b !== b) return null;
  return answer.equal;
}

/** How long the settings stay unchanged before the engine is asked for the outline, in milliseconds. */
const OUTLINE_DELAY = 150;

/**
 * The outline of a distance characteristic as it is entered, from the
 * engine. `null` until the first answer; an engine that cannot answer gives
 * `error`.
 */
export function useDistanceOutline(settings: DistanceSettings): { outline: DistanceOutline | null; error: string | null } {
  const [state, setState] = useState<{ outline: DistanceOutline | null; error: string | null }>({ outline: null, error: null });
  const key = JSON.stringify(settings);
  useEffect(() => {
    let current = true;
    const timer = setTimeout(() => {
      engine.distanceOutline(JSON.parse(key) as DistanceSettings).then(
        (outline) => {
          if (current) setState({ outline, error: null });
        },
        (cause: unknown) => {
          if (current) setState({ outline: null, error: cause instanceof Error ? cause.message : String(cause) });
        },
      );
    }, OUTLINE_DELAY);
    return () => {
      current = false;
      clearTimeout(timer);
    };
  }, [key]);
  return state;
}
