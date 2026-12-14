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

// The liquid glass lens. Around the rim of a floating piece, what lies behind
// it is bent inwards, as through the rounded edge of a thick pane. The browser
// does the bending with an SVG filter; this draws each filter's map to size.

const PIECES = ".chat-head, .composer, .turns, .dialog, .toast, .need, .palette";
const BEVEL = 22; // how far in from the edge the glass curves
const BEND = 46; // how far the curve throws what is behind it
const SVG = "http://www.w3.org/2000/svg";

// Only Chromium can bend what is behind a piece. WebKit accepts the same style
// and then draws nothing, so other web views keep the plain blur of glass.css.
const BENDS = navigator.userAgentData?.brands.some((b) => b.brand === "Chromium") ?? false;

let defs = null;
let sizes = null;
let changes = null;
const filters = new Map();

/* Red says how far to look sideways for a pixel, green how far up or down. */
function map(width, height, radius) {
  const canvas = document.createElement("canvas");
  canvas.width = width;
  canvas.height = height;
  const context = canvas.getContext("2d");
  const picture = context.createImageData(width, height);
  const { data } = picture;
  const bevel = Math.min(BEVEL, width / 2, height / 2);
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      // Distance in from the rounded edge, and which way is out.
      const px = x + 0.5 - width / 2;
      const py = y + 0.5 - height / 2;
      const qx = Math.abs(px) - (width / 2 - radius);
      const qy = Math.abs(py) - (height / 2 - radius);
      let inside;
      let nx = 0;
      let ny = 0;
      if (qx > 0 && qy > 0) {
        const far = Math.hypot(qx, qy);
        inside = radius - far;
        nx = (qx / far) * Math.sign(px);
        ny = (qy / far) * Math.sign(py);
      } else {
        inside = radius - Math.max(qx, qy);
        if (qx > qy) nx = Math.sign(px);
        else ny = Math.sign(py);
      }
      const bend = Math.max(0, 1 - inside / bevel) ** 2;
      const at = (y * width + x) * 4;
      data[at] = 128 - nx * bend * 127;
      data[at + 1] = 128 - ny * bend * 127;
      data[at + 2] = 128;
      data[at + 3] = 255;
    }
  }
  context.putImageData(picture, 0, 0);
  return canvas.toDataURL();
}

function node(name, attributes) {
  const element = document.createElementNS(SVG, name);
  for (const [key, value] of Object.entries(attributes)) element.setAttribute(key, value);
  return element;
}

/* One filter for each size, made when first needed. */
function filterFor(width, height, radius) {
  const key = `${width}x${height}x${radius}`;
  if (!filters.has(key)) {
    if (filters.size > 60) {
      defs.replaceChildren();
      filters.clear();
    }
    const filter = node("filter", {
      id: `lens-${key}`, x: 0, y: 0, width, height, filterUnits: "userSpaceOnUse", "color-interpolation-filters": "sRGB",
    });
    filter.append(
      node("feImage", { href: map(width, height, radius), x: 0, y: 0, width, height, result: "map", preserveAspectRatio: "none" }),
      node("feDisplacementMap", { in: "SourceGraphic", in2: "map", scale: BEND, xChannelSelector: "R", yChannelSelector: "G" }),
    );
    defs.append(filter);
    filters.set(key, filter.id);
  }
  return filters.get(key);
}

function fit(element) {
  const width = element.offsetWidth;
  const height = element.offsetHeight;
  if (!BENDS || !width || !height) return;
  const radius = Math.round(Math.min(parseFloat(getComputedStyle(element).borderTopLeftRadius) || 0, width / 2, height / 2));
  element.style.backdropFilter = `url(#${filterFor(width, height, radius)}) blur(8px) saturate(180%)`;
}

function watch() {
  for (const piece of document.querySelectorAll(PIECES)) sizes.observe(piece);
  // Messages scroll under the composer, so they need to know how tall it is.
  const dock = document.querySelector(".dock");
  if (dock) sizes.observe(dock);
}

/** Turns the lens on for the glass theme and off for the others. */
export function lens(on) {
  if (!on) {
    if (!sizes) return;
    changes.disconnect();
    sizes.disconnect();
    sizes = null;
    for (const piece of document.querySelectorAll(PIECES)) piece.style.backdropFilter = "";
    return;
  }
  if (sizes) return;
  if (!defs) {
    const holder = node("svg", { width: 0, height: 0, "aria-hidden": "true", style: "position:absolute" });
    defs = node("defs", {});
    holder.append(defs);
    document.body.append(holder);
  }
  sizes = new ResizeObserver((entries) => {
    for (const { target } of entries) {
      if (target.matches(".dock")) target.parentElement.style.setProperty("--dock-h", `${target.offsetHeight}px`);
      else fit(target);
    }
  });
  changes = new MutationObserver(watch);
  changes.observe(document.body, { childList: true, subtree: true });
  watch();
}
