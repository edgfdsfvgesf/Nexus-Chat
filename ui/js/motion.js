//  _____                                                                  _____
// ( ___ )                                                                ( ___ )
//  |   |~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~|   |
//  |   |      ***** *     **                                              |   |
//  |   |   ******  **    **** *                                           |   |
//  |   |  **   *  * **    ****                                            |   |
//  |   | *    *  *  **    * *                                             |   |
//  |   |     *  *    **   *           ***    ***  **   ****       ****    |   |
//  |   |    ** **    **   *    ***   * ***  **** * **    ***  *  * **** * |   |
//  |   |    ** **     **  *   * ***     *** *****  **     ****  **  ****  |   |
//  |   |    ** **     **  *  *   ***     ***  **   **      **  ****       |   |
//  |   |    ** **      ** * **    ***     ***      **      **    ***      |   |
//  |   |    ** **      ** * ********     * ***     **      **      ***    |   |
//  |   |    *  **       *** *******     *   ***    **      **        ***  |   |
//  |   |       *        *** **         *     ***   **      **   ****  **  |   |
//  |   |   ****          ** ****    * *       *** * ******* ** * **** *   |   |
//  |   |  *  *****           ******* *         ***   *****   **   ****    |   |
//  |   | *     **             *****                                       |   |
//  |   | *                                                                |   |
//  |   |  **                                                              |   |
//  |___|~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~|___|
// (_____)                                                                (_____)
//                                 Put your AIs in the same room

// Movement shared around the app. Everything here does nothing when animation
// is turned off, in Settings or by the system.

const reduced = matchMedia("(prefers-reduced-motion: reduce)");

export const animated = () => document.documentElement.dataset.motion !== "off" && !reduced.matches;

const EASE = "cubic-bezier(.22, 1, .36, 1)";

/** Animates one element if motion is on. */
export function play(el, frames, duration = 220, options = {}) {
  return animated() ? el.animate(frames, { duration, easing: EASE, ...options }) : null;
}

/** Remembers where each marked element was, so a redraw can glide it there. */
const places = new Map();

/** Call after redrawing: elements with data-flip move from their old place. */
export function glide(container) {
  for (const el of container.querySelectorAll("[data-flip]")) {
    const key = el.dataset.flip;
    const now = el.getBoundingClientRect();
    const was = places.get(key);
    places.set(key, now);
    if (!was) continue;
    const [dx, dy] = [was.left - now.left, was.top - now.top];
    if (dx || dy) play(el, [{ transform: `translate(${dx}px, ${dy}px)` }, { transform: "none" }], 320);
  }
}

/* The highlight that slides between the choices of a segmented control or tabs.
   Controls are rebuilt on redraw, so where it was is remembered by name. */
const pills = new Map();

function slide(group) {
  const chosen = group.querySelector('[aria-pressed="true"], [aria-selected="true"], .active');
  if (!chosen || !chosen.offsetWidth) return;
  const name = group.getAttribute("aria-label") || group.className;
  let pill = group.querySelector(":scope > .slider");
  if (!pill) {
    pill = document.createElement("i");
    pill.className = "slider";
    group.prepend(pill);
  }
  const to = { x: chosen.offsetLeft, y: chosen.offsetTop, w: chosen.offsetWidth, h: chosen.offsetHeight };
  const was = pills.get(name);
  pills.set(name, to);
  const at = (p) => ({ transform: `translate(${p.x}px, ${p.y}px)`, width: `${p.w}px`, height: `${p.h}px` });
  const moved = was && (was.x !== to.x || was.y !== to.y || was.w !== to.w);
  Object.assign(pill.style, at(to));
  if (moved) play(pill, [at(was), at(to)], 340);
}

const GROUPS = ".seg, .panel-tabs, .settings-nav";

/** Keeps every sliding highlight on the chosen item, whoever changes it. */
export function watchSliders() {
  let queued = false;
  const run = () => {
    queued = false;
    document.querySelectorAll(GROUPS).forEach(slide);
  };
  const later = () => {
    if (!queued) queued = !!requestAnimationFrame(run);
  };
  new MutationObserver((changes) => {
    // Moving the highlight is itself a change; it must not start another.
    if (changes.every((c) => c.target.classList?.contains("slider"))) return;
    later();
  }).observe(document.body, { subtree: true, childList: true, attributes: true, attributeFilter: ["aria-pressed", "aria-selected", "class"] });
  addEventListener("resize", later);
  later();
}

/** Opens or shuts a block by its real height. */
export function expand(el, open) {
  el.classList.toggle("open", open);
  el.setAttribute("aria-hidden", String(!open));
}
