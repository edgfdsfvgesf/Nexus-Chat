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

// The documentation page: marks where you are in the list, narrows the page to
// the sections that match a search, and adds copy buttons to the commands.

const links = [...document.querySelectorAll(".toc a")];
const sections = links.map((link) => document.querySelector(link.getAttribute("href")));
const search = document.querySelector(".toc input");
const count = document.querySelector(".toc .count");
const none = document.querySelector(".page .none");
const list = document.querySelector(".toc details");
const narrow = matchMedia("(max-width: 900px)");

function mark() {
  const shown = sections.filter((section) => !section.hidden);
  // The last sections are too short to reach the top, so the foot of the page
  // counts as being in the last one.
  const atFoot = scrollY + innerHeight >= document.documentElement.scrollHeight - 4;
  const current = atFoot
    ? shown.at(-1)
    : shown.findLast((section) => section.getBoundingClientRect().top < 140) ?? shown[0];
  links.forEach((link, i) => {
    link.toggleAttribute("aria-current", sections[i] === current);
  });
}

/* Paints every match, without changing the text itself. */
function highlight(query) {
  if (!window.Highlight) return;
  CSS.highlights.delete("found");
  if (query.length < 2) return;
  const ranges = [];
  for (const section of sections) {
    if (section.hidden) continue;
    const walker = document.createTreeWalker(section, NodeFilter.SHOW_TEXT);
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
      const text = node.textContent.toLowerCase();
      for (let at = text.indexOf(query); at >= 0; at = text.indexOf(query, at + query.length)) {
        const range = new Range();
        range.setStart(node, at);
        range.setEnd(node, at + query.length);
        ranges.push(range);
      }
    }
  }
  CSS.highlights.set("found", new Highlight(...ranges));
}

function find() {
  const query = search.value.trim().toLowerCase();
  sections.forEach((section, i) => {
    section.hidden = !section.textContent.toLowerCase().includes(query);
    links[i].parentElement.hidden = section.hidden;
  });
  const shown = sections.filter((section) => !section.hidden);
  none.hidden = shown.length > 0;
  count.textContent = query ? `${shown.length} of ${sections.length} sections match` : "";
  highlight(query);
  // Start reading at the first match if it is off the screen above.
  if (query && shown[0] && shown[0].getBoundingClientRect().top < 0) shown[0].scrollIntoView();
  mark();
}

/* Commands with a token to fill in are not offered for copying: pasted as they
   are, they would not work. */
for (const block of document.querySelectorAll(".page pre")) {
  if (/YOUR_TOKEN|<chat>|\[--/.test(block.textContent)) continue;
  const wrap = document.createElement("div");
  wrap.className = "command";
  const button = document.createElement("button");
  button.type = "button";
  button.textContent = "Copy";
  button.addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText(block.textContent);
      button.textContent = "Copied";
    } catch {
      getSelection().selectAllChildren(block);
      button.textContent = "Press Ctrl C";
    }
    setTimeout(() => { button.textContent = "Copy"; }, 1600);
  });
  block.replaceWith(wrap);
  wrap.append(block, button);
}

// The list of sections is folded on a phone and always open beside the text.
const fold = () => { list.open = !narrow.matches; };
narrow.addEventListener("change", fold);
fold();
list.addEventListener("click", (event) => {
  if (narrow.matches && event.target.closest("a")) list.open = false;
});

search.addEventListener("input", find);
addEventListener("keydown", (event) => {
  if (event.key === "/" && document.activeElement !== search) {
    event.preventDefault();
    search.focus();
  } else if (event.key === "Escape" && document.activeElement === search) {
    search.value = "";
    find();
    search.blur();
  }
});
addEventListener("scroll", mark, { passive: true });
mark();
