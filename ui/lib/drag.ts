// Dragging rows with the pointer (the sidebar's sessions and folders, a file panel's files): the
// window takes files dropped from the system itself, which leaves no HTML drag and drop inside it.

let moved = false;
/** A drag just ended: the click that follows isn't one on the row. */
export const dragged = () => moved;

/** Follows a drag that starts at `e` once it has moved a little: `over` on each move, then
 *  `done(true)` on release, `done(false)` if cancelled (Escape too). */
export function follow(e: PointerEvent, over: (m: PointerEvent) => void, done: (dropped: boolean) => void) {
  if (e.button !== 0) return;
  const el = e.currentTarget as HTMLElement;
  const [x0, y0] = [e.clientX, e.clientY];
  let moving = false;
  const move = (m: PointerEvent) => {
    if (!moving) {
      if (Math.hypot(m.clientX - x0, m.clientY - y0) < 6) return;
      el.setPointerCapture(m.pointerId);
      moving = moved = true;
    }
    over(m);
  };
  const stop = (dropped: boolean) => {
    removeEventListener("pointermove", move);
    removeEventListener("pointerup", end);
    removeEventListener("pointercancel", end);
    removeEventListener("keydown", key, true);
    if (moving) done(dropped);
    setTimeout(() => (moved = false));
  };
  const end = (u: PointerEvent) => stop(u.type === "pointerup");
  const key = (k: KeyboardEvent) => {
    if (k.key !== "Escape" || !moving) return;
    k.preventDefault();
    k.stopPropagation();
    stop(false);
  };
  addEventListener("pointermove", move);
  addEventListener("pointerup", end);
  addEventListener("pointercancel", end);
  addEventListener("keydown", key, true);
}
