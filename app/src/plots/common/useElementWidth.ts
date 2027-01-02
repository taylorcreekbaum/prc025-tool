// The width a plot has on the page. A plot fills the width it is given and
// draws for exactly that many pixels, so that lines stay crisp and scales
// stay true at every size of the window.
import { useLayoutEffect, useState, type RefObject } from "react";

/** Width of the element in whole pixels; `null` until it has been measured (and where nothing can be measured). */
export function useElementWidth(ref: RefObject<HTMLElement | null>): number | null {
  const [width, setWidth] = useState<number | null>(null);
  useLayoutEffect(() => {
    const element = ref.current;
    if (!element) return undefined;
    const measure = () => {
      const next = Math.floor(element.clientWidth);
      if (next > 0) setWidth((previous) => (previous === next ? previous : next));
    };
    measure();
    if (typeof ResizeObserver === "undefined") return undefined;
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    return () => observer.disconnect();
  }, [ref]);
  return width;
}
