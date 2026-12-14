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

// The home page: the orb that gathers into the mark as you scroll, the tour of
// the app, and what a visitor who is not on Windows is offered.

import { ORB, makeOrb, particles, drawDots, drawMark, smooth, clamp } from "./orb.js";

const still = matchMedia("(prefers-reduced-motion: reduce)").matches;

function hero() {
  const stage = document.querySelector(".stage");
  const canvas = document.getElementById("orb");
  const intro = document.querySelector(".intro");
  const caption = document.querySelector(".gathered");
  const context = canvas.getContext("2d");
  const dots = particles();

  let width = 0;
  let height = 0;
  let scale = 1;
  let orb = null;
  let count = 0;
  let visible = true;
  let progress = 0;
  let pointer = null;
  let turn = null;
  let time = 0;
  let last = null;

  /* Where the orb rests: beside the words on a wide screen, above them on a
     narrow one. */
  function rest() {
    if (width > 900) {
      const size = Math.min(width * 0.44, height * 0.74, 620);
      return { x: width - size / 2 - Math.max(32, (width - 1180) / 2), y: height / 2 + 20, size };
    }
    const room = still ? height * 0.42 : intro.offsetTop - 80;
    const size = Math.max(120, Math.min(width * 0.82, room));
    return { x: width / 2, y: 68 + Math.max(size, room) / 2, size };
  }

  function resize() {
    scale = Math.min(2, devicePixelRatio || 1);
    width = canvas.clientWidth;
    height = canvas.clientHeight;
    canvas.width = Math.round(width * scale);
    canvas.height = Math.round(height * scale);
    // About three screen pixels to a dot, capped so a large screen stays fast.
    const next = Math.min(176, Math.round((rest().size * scale) / 3));
    if (next !== count) orb = makeOrb((count = next));
    draw();
  }

  function scrolled() {
    const travel = stage.offsetHeight - height;
    progress = travel > 0 ? clamp(-stage.getBoundingClientRect().top / travel) : 0;
    const gone = smooth(0.04, 0.34, progress);
    intro.style.opacity = 1 - gone;
    intro.style.transform = `translateY(${gone * -36}px)`;
    intro.style.visibility = gone === 1 ? "hidden" : "";
    caption.style.opacity = smooth(0.7, 0.86, progress);
    if (still) draw();
  }

  function draw() {
    if (!orb) return;
    const from = rest();
    const centred = smooth(0.04, 0.44, progress);
    const x = from.x + (width / 2 - from.x) * centred;
    const y = from.y + (height / 2 - 30 - from.y) * centred;
    const size = from.size + (Math.min(from.size, height * 0.62) - from.size) * centred;
    const gather = smooth(0.24, 0.7, progress);
    const solid = smooth(0.7, 0.82, progress);

    context.setTransform(1, 0, 0, 1, 0, 0);
    context.clearRect(0, 0, canvas.width, canvas.height);
    const unit = (size / (ORB * 2)) * scale;
    context.setTransform(unit, 0, 0, unit, x * scale, y * scale);
    context.imageSmoothingEnabled = false;
    if (gather < 1) {
      context.globalAlpha = 1 - smooth(0, 0.65, gather);
      context.drawImage(orb(time, turn ?? undefined), -ORB, -ORB, ORB * 2, ORB * 2);
    }
    if (gather > 0 && solid < 1) {
      context.globalAlpha = smooth(0, 0.35, gather) * (1 - smooth(0.4, 1, solid));
      drawDots(context, dots, gather, time);
    }
    if (solid > 0) {
      context.globalAlpha = solid;
      drawMark(context);
    }
    context.globalAlpha = 1;
  }

  /* The shadow circles by itself, and leans away from the pointer when there
     is one, as if the pointer were the light. */
  function frame(now) {
    const step = last === null ? 0 : Math.min(50, now - last) / 1000;
    last = now;
    time += step;
    if (pointer) {
      const from = rest();
      const wanted = Math.atan2(from.y - pointer.y, from.x - pointer.x);
      turn ??= time * 0.7 + 1.9;
      turn += Math.atan2(Math.sin(wanted - turn), Math.cos(wanted - turn)) * Math.min(1, step * 5);
    } else {
      turn = null;
    }
    draw();
    if (visible) requestAnimationFrame(frame);
  }

  addEventListener("resize", resize);
  addEventListener("scroll", scrolled, { passive: true });
  resize();
  scrolled();
  if (still) return;

  canvas.parentElement.addEventListener("pointermove", (event) => {
    if (event.pointerType !== "mouse") return;
    const box = canvas.getBoundingClientRect();
    pointer = { x: event.clientX - box.left, y: event.clientY - box.top };
  });
  canvas.parentElement.addEventListener("pointerleave", () => { pointer = null; });
  // Nothing is drawn once the orb has scrolled off the screen.
  new IntersectionObserver(([entry]) => {
    const was = visible;
    visible = entry.isIntersecting;
    if (visible && !was) {
      last = null;
      requestAnimationFrame(frame);
    }
  }).observe(stage);
  requestAnimationFrame(frame);
}

/* Tabs under a sliding highlight, as in the app. */
function tour() {
  const tabs = [...document.querySelectorAll(".tabs button")];
  const link = document.querySelector(".shot");
  const image = link.querySelector("img");
  const caption = document.querySelector(".window figcaption");
  const pill = document.createElement("i");
  pill.setAttribute("aria-hidden", "true");
  document.querySelector(".tabs").prepend(pill);

  const slide = (tab) => {
    pill.style.width = `${tab.offsetWidth}px`;
    pill.style.height = `${tab.offsetHeight}px`;
    pill.style.transform = `translate(${tab.offsetLeft}px, ${tab.offsetTop}px)`;
  };
  const choose = (tab) => {
    for (const other of tabs) {
      other.setAttribute("aria-selected", String(other === tab));
      other.tabIndex = other === tab ? 0 : -1;
    }
    slide(tab);
    document.getElementById("shot").setAttribute("aria-labelledby", tab.id);
    image.src = link.href = `img/${tab.dataset.shot}.png`;
    image.alt = caption.textContent = tab.dataset.say;
    image.style.setProperty("--focus", tab.dataset.focus);
    // Fade in once the picture is there, however long it takes to arrive.
    if (!still) image.decode().catch(() => {}).then(() => {
      image.animate([{ opacity: 0.2, filter: "blur(6px)" }, { opacity: 1, filter: "none" }], { duration: 320, easing: "ease-out" });
    });
  };
  tabs.forEach((tab, i) => {
    tab.tabIndex = i ? -1 : 0;
    tab.addEventListener("click", () => choose(tab));
    tab.addEventListener("keydown", (event) => {
      const to = { ArrowRight: i + 1, ArrowLeft: i - 1, Home: 0, End: tabs.length - 1 }[event.key];
      if (to === undefined) return;
      event.preventDefault();
      const next = tabs[(to + tabs.length) % tabs.length];
      next.focus();
      choose(next);
    });
  });
  const place = () => slide(tabs.find((tab) => tab.getAttribute("aria-selected") === "true"));
  addEventListener("resize", place);
  document.fonts.ready.then(place);

  // The other pictures are fetched ahead once the page is up, so a tab never
  // shows an empty frame.
  addEventListener("load", () => {
    for (const tab of tabs.slice(1)) new Image().src = `img/${tab.dataset.shot}.png`;
  });

  // A large, still piece of the orb lies behind the window, in fine grain.
  const field = document.querySelector(".field");
  const picture = makeOrb(420)(2.2, 1.3);
  field.width = field.height = picture.width;
  field.getContext("2d").drawImage(picture, 0, 0);
}

/* The installer only runs on Windows. A Mac or Linux computer is offered the
   beta, and anything else is handed the address to open on a computer. */
function elsewhere() {
  const agent = navigator.userAgent;
  if (/Windows/.test(agent)) return;
  // An iPad calls itself a Mac, but has a touch screen.
  const computer = /Macintosh|Linux/.test(agent) && !/Android/.test(agent) && navigator.maxTouchPoints < 2;
  for (const link of document.querySelectorAll("[data-download]")) {
    if (computer) {
      link.href = "https://github.com/edgfdsfvgesf/Nexus-Chat/releases";
      link.textContent = `Untested beta for ${/Macintosh/.test(agent) ? "macOS" : "Linux"}`;
      continue;
    }
    const button = document.createElement("button");
    button.type = "button";
    button.className = link.className;
    button.textContent = "Copy link for your PC";
    button.addEventListener("click", async () => {
      const address = location.origin + location.pathname;
      try {
        await navigator.clipboard.writeText(address);
        button.textContent = "Link copied";
      } catch {
        button.textContent = address;
      }
      setTimeout(() => { button.textContent = "Copy link for your PC"; }, 2400);
    });
    link.replaceWith(button);
  }
  if (computer) return;
  const fine = document.querySelector(".intro [data-fine]");
  fine.textContent = fine.textContent.replace(", for Windows 10 and 11.", ". It installs on a Windows 10 or 11 PC.");
}

/* The top bar draws its edge once the page has moved under it. */
function topBar() {
  const bar = document.querySelector(".top");
  const update = () => bar.classList.toggle("under", scrollY > 8);
  addEventListener("scroll", update, { passive: true });
  update();
}

topBar();
elsewhere();
hero();
tour();
