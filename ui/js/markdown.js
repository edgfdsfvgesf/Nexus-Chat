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

// Enough Markdown for chat messages. Builds nodes, never HTML strings, so
// nothing an AI writes can run.

import { h } from "./dom.js";

const escape = (text) => text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");

function inline(text, names) {
  const mention = names.length ? `|@(?:${names.map(escape).join("|")})(?![A-Za-z0-9])` : "";
  const pattern = new RegExp("(`[^`\\n]+`|\\*\\*[^*\\n]+\\*\\*|https?://[^\\s<>\"')\\]]+" + mention + ")", "i");
  return text.split(new RegExp(pattern, "gi")).map((part, index) => {
    if (index % 2 === 0) return part;
    if (part.startsWith("`")) return h("code", {}, part.slice(1, -1));
    if (part.startsWith("**")) return h("b", {}, part.slice(2, -2));
    if (part.startsWith("@")) return h("span", { class: "mention" }, part);
    return h("a", { href: part, target: "_blank", rel: "noreferrer noopener" }, part);
  });
}

export function markdown(source, names = []) {
  const out = [];
  const lines = source.split("\n");
  let paragraph = [];
  let list = null;

  const flush = () => {
    if (paragraph.length) out.push(h("p", {}, inline(paragraph.join("\n"), names)));
    paragraph = [];
    list = null;
  };

  for (let i = 0; i < lines.length; i++) {
    const line = lines[i];
    if (line.trimStart().startsWith("```")) {
      flush();
      const code = [];
      while (++i < lines.length && !lines[i].trimStart().startsWith("```")) code.push(lines[i]);
      out.push(h("pre", {}, h("code", {}, code.join("\n"))));
      continue;
    }
    const item = line.match(/^\s*(?:([-*])|\d+[.)])\s+(.*)$/);
    const heading = line.match(/^#{1,6}\s+(.*)$/);
    if (item) {
      const tag = item[1] ? "ul" : "ol";
      if (!list || list.tagName.toLowerCase() !== tag) {
        flush();
        list = h(tag);
        out.push(list);
      }
      list.append(h("li", {}, inline(item[2], names)));
    } else if (heading) {
      flush();
      out.push(h("h3", {}, inline(heading[1], names)));
    } else if (!line.trim()) {
      flush();
    } else {
      list = null;
      paragraph.push(line);
    }
  }
  flush();
  return out;
}
