import { useLayoutEffect, useRef } from "react";

const active =
  ':scope > button:is([aria-current="page"],[aria-checked="true"],[aria-pressed="true"],[aria-selected="true"],.active)';
const reduced = matchMedia("(prefers-reduced-motion: reduce)");

// Единая линза под выбранным пунктом. На каждом шаге движется только transform.
// Размеры читаем при выборе и изменении раскладки, не на каждом кадре.
export function Liquid({ value }: { value: unknown }) {
  const ref = useRef<HTMLSpanElement>(null);
  const target = useRef<HTMLElement | null>(null);
  const motion = useRef<Animation | null>(null);
  useLayoutEffect(() => {
    const lens = ref.current!,
      group = lens.parentElement!;
    function sync() {
      const next = group.querySelector<HTMLElement>(active);
      if (!next) {
        lens.hidden = true;
        target.current = null;
        motion.current?.cancel();
        return;
      }
      const old = target.current;
      const x = next.offsetLeft,
        y = next.offsetTop,
        w = next.offsetWidth,
        h = next.offsetHeight;
      if (!w || !h) return;
      const moved = old !== next;
      const root = document.documentElement;
      const animate =
        old && moved && !reduced.matches && root.dataset.animations !== "off" && !lens.hidden;
      const rect = animate ? lens.getBoundingClientRect() : null;
      const dest = rect ? group.getBoundingClientRect() : null;
      if (
        !moved &&
        lens.style.left === x + "px" &&
        lens.style.top === y + "px" &&
        lens.style.width === w + "px" &&
        lens.style.height === h + "px"
      )
        return;
      motion.current?.cancel();
      target.current = next;
      lens.hidden = false;
      Object.assign(lens.style, {
        transform: "",
        left: x + "px",
        top: y + "px",
        width: w + "px",
        height: h + "px",
      });
      if (!rect || !dest || !rect.width) return;
      const dx =
        rect.left + rect.width / 2 - (dest.left + group.clientLeft - group.scrollLeft + x + w / 2);
      const dy =
        rect.top + rect.height / 2 - (dest.top + group.clientTop - group.scrollTop + y + h / 2);
      const stretch = Math.min(0.25, Math.hypot(dx, dy) / 650);
      const pose = (t: number, sx: number, sy: number) =>
        `translate3d(${dx * t}px,${dy * t}px,0) scale(${sx},${sy})`;
      motion.current = lens.animate(
        [
          {
            transform: pose(1, rect.width / w, rect.height / h),
            easing: "cubic-bezier(.27,.04,.37,1)",
          },
          {
            transform: pose(0.44, 1 + stretch, 0.935),
            offset: 0.32,
            easing: "cubic-bezier(.2,.62,.35,1)",
          },
          {
            transform: pose(-0.018, 0.97, 1.035),
            offset: 0.7,
            easing: "cubic-bezier(.25,.68,.3,1)",
          },
          { transform: "none" },
        ],
        { duration: 380 * Number(root.style.getPropertyValue("--speed") || 1) },
      );
    }
    sync();
    const observer = new ResizeObserver(sync);
    observer.observe(group);
    group.querySelectorAll(":scope > button").forEach((el) => observer.observe(el));
    return () => observer.disconnect();
  }, [value]);

  useLayoutEffect(() => {
    const lens = ref.current!,
      group = lens.parentElement!;
    if (!group.matches(".switcher,.settings-tabs,.choice,.segmented")) return;
    // Размеры фиксируем один раз в начале жеста. Во время движения
    // не меняем страницу и не читаем раскладку.
    function begin(event: PointerEvent) {
      const selected = target.current;
      if (
        !selected ||
        !event.isPrimary ||
        event.button !== 0 ||
        !selected.contains(event.target as Node) ||
        lens.hidden ||
        !lens.offsetWidth
      )
        return;
      const buttons = Array.from(
        group.querySelectorAll<HTMLButtonElement>(":scope > button:not(:disabled)"),
      );
      const centers = buttons.map((b) => b.offsetLeft + b.offsetWidth / 2);
      const origin = centers[buttons.indexOf(selected as HTMLButtonElement)];
      if (origin === undefined || buttons.some((b) => b.offsetTop !== selected.offsetTop)) return;
      const low = centers[0] - origin,
        high = centers[centers.length - 1] - origin;
      const id = event.pointerId;
      let dx = 0,
        held = false;
      const animated = !reduced.matches && document.documentElement.dataset.animations !== "off";
      function move(e: PointerEvent) {
        if (e.pointerId !== id || selected !== target.current) return;
        const offset = e.clientX - event.clientX;
        if (!held) {
          if (Math.abs(offset) < 4) return;
          group.setPointerCapture(id);
          motion.current?.cancel();
          held = true;
          lens.classList.add("held");
        }
        dx = Math.max(low, Math.min(high, offset));
        const resistance = Math.max(-10, Math.min(10, (offset - dx) * 0.15));
        lens.style.transform = `translate3d(${dx + resistance}px,0,0) scale(${animated ? 1.06 : 1})`;
      }
      function end(e: PointerEvent) {
        if (e.pointerId !== id) return;
        cleanup();
        if (!held) return;
        lens.classList.remove("held");
        const nearest = centers.reduce(
          (best, c, i) =>
            Math.abs(c - origin - dx) < Math.abs(centers[best] - origin - dx) ? i : best,
          0,
        );
        const next = buttons[nearest];
        const from = lens.style.transform;
        if (e.type === "pointerup" && selected === target.current && selected !== next) {
          next.focus({ preventScroll: true });
          next.click();
        }
        // При смене выбора sync измерит позицию линзы прямо под пальцем.
        requestAnimationFrame(() => {
          if (!lens.isConnected || lens.style.transform !== from) return;
          lens.style.transform = "";
          if (animated)
            motion.current = lens.animate([{ transform: from }, { transform: "none" }], {
              duration: 255,
              easing: "cubic-bezier(.22,1.3,.33,1)",
            });
        });
      }
      function cleanup() {
        window.removeEventListener("pointermove", move);
        window.removeEventListener("pointerup", end);
        window.removeEventListener("pointercancel", end);
      }
      stop?.();
      stop = cleanup;
      window.addEventListener("pointermove", move);
      window.addEventListener("pointerup", end);
      window.addEventListener("pointercancel", end);
    }
    let stop: (() => void) | undefined;
    group.addEventListener("pointerdown", begin);
    return () => {
      stop?.();
      group.removeEventListener("pointerdown", begin);
    };
  }, []);
  return <span className="liquid-indicator" ref={ref} aria-hidden="true" />;
}
