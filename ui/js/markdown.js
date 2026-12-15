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

// Markdown for chat messages and documents. Builds nodes, never HTML strings,
// so nothing an AI writes can run. Pictures are not loaded: a link stays a link.

import { h } from "./dom.js";

const escape = (text) => text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");

const link = (href, children) => h("a", { href, target: "_blank", rel: "noreferrer noopener", title: href }, children);

/* Says whether a message number is one in this chat. */
let known = () => false;
export const refersTo = (test) => { known = test; };

function reference(id) {
  if (!known(id)) return `#${id}`;
  return h("button", {
    class: "msg-ref", type: "button",
    onclick: () => {
      const found = document.querySelector(`[data-id="${id}"]`);
      if (!found) return;
      found.scrollIntoView({ block: "center", behavior: "smooth" });
      found.animate([{ background: "var(--accent-soft)" }, { background: "transparent" }], 1600);
    },
  }, `#${id}`);
}

/* The marks found inside a line. The one that starts first wins; on a tie the
   one listed first does. */
const SPANS = [
  [/`([^`\n]+)`/, ([, code]) => h("code", {}, code)],
  [/(?<![\w&#/])#([1-9]\d{0,5})(?![\w-])/, ([, id]) => reference(Number(id))],
  [/!?\[([^\]\n]*)\]\((https?:\/\/[^\s)]+)\)/, ([, label, href], inside) => link(href, label ? inside(label) : href)],
  [/\*\*(?=\S)([\s\S]*?\S)\*\*(?!\*)/, ([, text], inside) => h("strong", {}, inside(text))],
  [/~~(?=\S)([\s\S]*?\S)~~/, ([, text], inside) => h("del", {}, inside(text))],
  [/(?<![\w*])\*(?=[^\s*])([^*\n]*?[^\s*])\*(?![\w*])/, ([, text], inside) => h("em", {}, inside(text))],
  [/(?<![\w\\])_(?=[^\s_])([^_\n]*?[^\s_])_(?!\w)/, ([, text], inside) => h("em", {}, inside(text))],
  [/https?:\/\/[^\s<>"')\]]*[^\s<>"')\].,;:!?*_~]/, ([href]) => link(href, href)],
];

function inline(text, names) {
  const spans = names.length
    ? [...SPANS, [new RegExp(`@(?:${names.map(escape).join("|")})(?![A-Za-z0-9])`, "i"), ([who]) => h("span", { class: "mention" }, who)]]
    : SPANS;
  const inside = (part) => inline(part, names);
  const out = [];
  let rest = text;
  while (rest) {
    let first = null;
    for (const [pattern, build] of spans) {
      const match = pattern.exec(rest);
      if (match && (!first || match.index < first.match.index)) first = { match, build };
    }
    if (!first) break;
    out.push(rest.slice(0, first.match.index), first.build(first.match, inside));
    rest = rest.slice(first.match.index + first.match[0].length);
  }
  out.push(rest);
  return out;
}

const FENCE = /^\s*(```|~~~)\s*([\w+#.-]*)/;
const HEADING = /^(#{1,6})\s+(.*)$/;
const RULE = /^\s*([-*_])(\s*\1){2,}\s*$/;
const ITEM = /^(\s*)([-*+]|\d{1,9}[.)])\s+(.*)$/;
const QUOTE = /^\s*>\s?/;
const DIVIDER = /^\s*\|?\s*:?-+:?\s*(\|\s*:?-+:?\s*)*\|?\s*$/;

const cells = (line) => line.trim().replace(/^\||\|$/g, "").split(/(?<!\\)\|/).map((c) => c.trim().replaceAll("\\|", "|"));

function codeBlock(code, language) {
  const copy = h("button", {
    class: "copy", type: "button",
    onclick: async () => {
      await navigator.clipboard.writeText(code);
      copy.textContent = "Copied";
      setTimeout(() => { copy.textContent = "Copy"; }, 1400);
    },
  }, "Copy");
  return h("div", { class: "block" }, h("div", { class: "block-head" }, h("span", {}, language || "Code"), copy), h("pre", {}, h("code", {}, code)));
}

function table(lines, names) {
  const [head, divider, ...rows] = lines;
  const align = cells(divider).map((c) => (c.endsWith(":") ? (c.startsWith(":") ? "center" : "right") : ""));
  const row = (tag, line) => h("tr", {}, cells(head).map((_, i) =>
    h(tag, { style: align[i] ? `text-align:${align[i]}` : null }, inline(cells(line)[i] ?? "", names))));
  return h("div", { class: "table" }, h("table", {}, h("thead", {}, row("th", head)), h("tbody", {}, rows.map((r) => row("td", r)))));
}

/* A list and the lists inside it, told apart by how far each line is indented. */
function list(lines, names) {
  const levels = [];
  let root = null;
  let item = null;
  for (const line of lines) {
    const found = line.match(ITEM);
    if (!found) {
      // A line that only carries on the item above it.
      item?.append(" ", ...inline(line.trim(), names));
      continue;
    }
    const [, space, marker, text] = found;
    const indent = space.length;
    const tag = /\d/.test(marker) ? "ol" : "ul";
    while (levels.length > 1 && indent < levels.at(-1).indent) levels.pop();
    let level = levels.at(-1);
    if (!level || indent > level.indent + 1) {
      const element = h(tag, { start: tag === "ol" && parseInt(marker, 10) !== 1 ? parseInt(marker, 10) : null });
      if (level) item.append(element);
      else root = element;
      level = { indent, element };
      levels.push(level);
    }
    const task = text.match(/^\[([ xX])\]\s+(.*)$/);
    item = task
      ? h("li", { class: task[1] === " " ? "check" : "check done" }, h("i", { "aria-label": task[1] === " " ? "Not done" : "Done" }), inline(task[2], names))
      : h("li", {}, inline(text, names));
    level.element.append(item);
  }
  return root;
}

export function markdown(source, names = []) {
  const out = [];
  const lines = source.replaceAll("\r\n", "\n").split("\n");
  let paragraph = [];
  const flush = () => {
    if (paragraph.length) out.push(h("p", {}, inline(paragraph.join("\n"), names)));
    paragraph = [];
  };
  /* The lines from i on that pass the test, leaving i on the last of them. */
  let i = 0;
  const take = (test) => {
    const taken = [lines[i]];
    while (i + 1 < lines.length && test(lines[i + 1])) taken.push(lines[++i]);
    return taken;
  };

  for (; i < lines.length; i++) {
    const line = lines[i];
    const fence = line.match(FENCE);
    const heading = line.match(HEADING);
    if (line.trimStart().startsWith("<details")) {
      // The one piece of HTML models reach for: something folded away.
      flush();
      const block = [line];
      while (!block.at(-1).includes("</details>") && i + 1 < lines.length) block.push(lines[++i]);
      let inner = block.join("\n").replace(/<\/?details[^>]*>/g, "");
      const titled = inner.match(/<summary>([\s\S]*?)<\/summary>/);
      if (titled) inner = inner.replace(titled[0], "");
      out.push(h("details", {}, h("summary", {}, inline(titled?.[1].trim() || "Details", names)), markdown(inner.trim(), names)));
    } else if (fence) {
      flush();
      const code = [];
      while (++i < lines.length && !lines[i].trimStart().startsWith(fence[1])) code.push(lines[i]);
      out.push(codeBlock(code.join("\n"), fence[2]));
    } else if (heading) {
      flush();
      out.push(h(`h${Math.min(6, heading[1].length + 2)}`, {}, inline(heading[2], names)));
    } else if (RULE.test(line)) {
      flush();
      out.push(h("hr"));
    } else if (QUOTE.test(line)) {
      flush();
      const quoted = take((next) => QUOTE.test(next)).map((l) => l.replace(QUOTE, ""));
      out.push(h("blockquote", {}, markdown(quoted.join("\n"), names)));
    } else if (line.includes("|") && DIVIDER.test(lines[i + 1] ?? "") && lines[i + 1].includes("-")) {
      flush();
      out.push(table(take((next) => next.includes("|")), names));
    } else if (ITEM.test(line)) {
      flush();
      out.push(list(take((next) => ITEM.test(next) || /^\s{2,}\S/.test(next)), names));
    } else if (!line.trim()) {
      flush();
    } else {
      paragraph.push(line);
    }
  }
  flush();
  return out;
}
