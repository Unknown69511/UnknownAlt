import { useLayoutEffect, useRef, useState } from "react";
import { EASE_CSS, useMotionOff, useReducedMotionFlag } from "../ui/motion";

const handoffOpacity = 0.12;

/** Fade the live controls before replacing them, then bring in their replacements. Only one
 * set is mounted at a time, including when the destination is a top-layer popover. */
export function useNavigationSwap<T extends string>(
  target: T,
  getElement: (shown: T) => HTMLElement | null,
  enterFrom: (shown: T) => string,
  enabled: boolean,
) {
  const reduced = useReducedMotionFlag();
  const animate = !useMotionOff() && enabled;
  const [displayed, setDisplayed] = useState(target);
  const shown = animate ? displayed : target;
  const previous = useRef(shown);
  const running = useRef<{ element: HTMLElement; animation: Animation } | null>(null);
  const changed = shown !== previous.current;

  useLayoutEffect(() => {
    const incoming = shown !== previous.current;
    previous.current = shown;
    const element = getElement(shown);
    const last = running.current;
    const leaving = shown !== target;
    const current = element && (leaving || last?.element === element) ? getComputedStyle(element) : null;
    // Start from the actual paint, even when resizing while the inline list or menu is still opening.
    const opacity = current?.opacity ?? (incoming ? handoffOpacity : 1);
    const translate = current?.translate ?? (incoming ? enterFrom(shown) : "0px");
    last?.animation.cancel();
    running.current = null;

    if (!animate || !element) {
      if (displayed !== target) setDisplayed(target);
      return;
    }
    if (!incoming && shown === target && !last) return;

    const from: Keyframe = { opacity };
    const to: Keyframe = { opacity: leaving ? handoffOpacity : 1 };
    if (!reduced) {
      from.translate = translate;
      to.translate = leaving ? translate : "0px";
    }
    const animation = element.animate([from, to], {
      duration: reduced ? (leaving ? 55 : 85) : (leaving ? 70 : 110),
      easing: leaving ? "ease-in" : EASE_CSS.out,
      fill: "both",
    });
    running.current = { element, animation };
    animation.onfinish = () => {
      if (running.current?.animation !== animation) return;
      if (leaving) setDisplayed(target);
      else {
        running.current = null;
        animation.cancel();
      }
    };
  }, [animate, displayed, enterFrom, getElement, reduced, shown, target]);

  useLayoutEffect(() => () => {
    running.current?.animation.cancel();
    running.current = null;
  }, []);

  return { shown, changed };
}
