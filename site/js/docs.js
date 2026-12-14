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

// The documentation page: marks where you are in the list, and narrows the
// page to the sections that match a search.

const links = [...document.querySelectorAll(".toc a")];
const sections = links.map((link) => document.querySelector(link.getAttribute("href")));
const search = document.querySelector(".toc input");
const none = document.querySelector(".page .none");

function mark() {
  const shown = sections.filter((section) => !section.hidden);
  const current = shown.findLast((section) => section.getBoundingClientRect().top < 140) ?? shown[0];
  links.forEach((link, i) => {
    link.toggleAttribute("aria-current", sections[i] === current);
  });
}

search.addEventListener("input", () => {
  const query = search.value.trim().toLowerCase();
  sections.forEach((section, i) => {
    section.hidden = !section.textContent.toLowerCase().includes(query);
    links[i].parentElement.hidden = section.hidden;
  });
  none.hidden = sections.some((section) => !section.hidden);
  mark();
});

addEventListener("scroll", mark, { passive: true });
mark();
