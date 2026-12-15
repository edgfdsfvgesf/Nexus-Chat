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

// The tour: a light on one part of the real screen at a time, with a line about
// what it does.

import { h } from "../dom.js";

const TOURS = {
  app: [
    [".side .nav.primary", "Start a chat", "Every piece of work is a chat. This opens a new one."],
    [".fresh textarea", "Say what you want done", "Write the goal in your own words, or leave it empty and the AIs will ask."],
    [".fresh .picks", "Pick who joins", "Choose which AIs are in this chat. You can change that later."],
    [".side [title='Dashboard']", "Your AIs", "Add, connect and edit AIs here, and find older chats."],
    [".side [title='Search']", "Find anything", "Search every message, or jump to a command. Ctrl K."],
    [".side [title='Settings']", "Change your mind", "Everything from setup is here, including running it again."],
  ],
  chat: [
    [".turns", "Whose turn it is", "The AI holding the turn lights up and shows what it is doing."],
    [".composer", "Talk to the room", "Write to everyone, or put @ and a name to choose who answers."],
    [".turns [title^='Stop']", "Stop everyone", "Halts all the AIs at once. Ctrl and the full stop key does too."],
    [".panel", "Keep track", "Tasks, the pinned brief every AI reads, shared files and the team."],
    [".chat-head [title='Web browser']", "A browser for the chat", "The AIs can look things up in it while you watch."],
  ],
};

const QUEUED = "nexus.tour.chat";

/** The chat's own tour waits until a chat is first open. */
export function queueChatTour() {
  localStorage.setItem(QUEUED, "1");
}

export function chatTourIfQueued() {
  if (!localStorage.getItem(QUEUED) || document.querySelector(".tour")) return;
  localStorage.removeItem(QUEUED);
  setTimeout(() => startTour("chat"), 500);
}

/** Where the card goes: beside the lit part, wherever there is room. */
function place(card, target) {
  const gap = 14;
  const { width, height } = card.getBoundingClientRect();
  const fit = (x, y) => [
    Math.min(Math.max(x, gap), innerWidth - width - gap),
    Math.min(Math.max(y, gap), innerHeight - height - gap),
  ];
  if (innerWidth - target.right > width + gap * 2) return fit(target.right + gap, target.top);
  if (innerHeight - target.bottom > height + gap * 2) return fit(target.left, target.bottom + gap);
  if (target.top > height + gap * 2) return fit(target.left, target.top - height - gap);
  return fit(target.left - width - gap, target.top);
}

export function startTour(name) {
  document.querySelector(".tour")?.remove();
  // Parts that are not on screen are left out.
  const shown = (selector) => document.querySelector(selector)?.getBoundingClientRect().width > 0;
  const steps = TOURS[name].filter(([selector]) => shown(selector));
  if (!steps.length) return;

  let at = 0;
  let last = "";
  let frame = 0;
  const spot = h("div", { class: "tour-spot" });
  const title = h("b", {});
  const text = h("p", {});
  const count = h("span", { class: "hint" });
  const back = h("button", { class: "btn ghost", type: "button", onclick: () => move(-1) }, "Back");
  const next = h("button", { class: "btn primary", type: "button", onclick: () => move(1) });
  const card = h("div", { class: "tour-card", role: "dialog", "aria-label": "Tour" },
    title, text,
    h("div", { class: "tour-row" }, count, h("button", { class: "btn ghost", type: "button", onclick: () => end() }, "End tour"), back, next));
  const veil = h("div", { class: "tour" }, spot, card);

  const end = () => {
    cancelAnimationFrame(frame);
    removeEventListener("keydown", keys, true);
    veil.remove();
  };
  const move = (by) => {
    if (at + by >= steps.length) return end();
    at = Math.max(at + by, 0);
    const [, heading, body] = steps[at];
    title.textContent = heading;
    text.textContent = body;
    count.textContent = `${at + 1} of ${steps.length}`;
    back.hidden = at === 0;
    next.textContent = at === steps.length - 1 ? "Done" : "Next";
    last = "";
    next.focus();
  };
  const keys = (event) => {
    const step = { ArrowRight: 1, ArrowLeft: -1 }[event.key];
    if (event.key !== "Escape" && !step) return;
    event.preventDefault();
    event.stopPropagation();
    if (step) move(step);
    else end();
  };

  // The screen redraws under the tour, so the lit part is found again each frame.
  const follow = () => {
    frame = requestAnimationFrame(follow);
    const target = document.querySelector(steps[at][0])?.getBoundingClientRect();
    if (!target) return;
    const key = [at, target.left, target.top, target.width, target.height, innerWidth, innerHeight].join();
    if (key === last) return;
    last = key;
    Object.assign(spot.style, {
      left: `${target.left - 5}px`, top: `${target.top - 5}px`,
      width: `${target.width + 10}px`, height: `${target.height + 10}px`,
    });
    const [x, y] = place(card, target);
    Object.assign(card.style, { left: `${x}px`, top: `${y}px` });
  };

  document.body.append(veil);
  addEventListener("keydown", keys, true);
  move(0);
  follow();
}
