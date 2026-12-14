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

// Runs inside a web page: its text, and a numbered list of the things that can
// be clicked or typed into. The numbers stay valid until the page changes.
(() => {
  const seen = (el) => {
    const box = el.getBoundingClientRect();
    const style = getComputedStyle(el);
    return box.width > 2 && box.height > 2 && style.visibility !== "hidden" && style.display !== "none";
  };
  const kind = (el) => {
    const tag = el.tagName.toLowerCase();
    if (tag === "a") return "link";
    if (tag === "input") return ["button", "submit", "reset"].includes(el.type) ? "button" : `input ${el.type}`;
    if (tag === "textarea" || el.isContentEditable) return "text box";
    if (tag === "select") return "menu";
    return el.getAttribute("role") || "button";
  };
  const name = (el) => (el.getAttribute("aria-label") || el.innerText || el.value || el.placeholder
    || el.title || el.querySelector("img")?.alt || el.name || "").replace(/\s+/g, " ").trim().slice(0, 80);

  const found = document.querySelectorAll("a[href], button, input:not([type=hidden]), textarea, select, summary, "
    + "[role=button], [role=link], [role=tab], [role=menuitem], [onclick], [contenteditable=true]");
  const refs = [];
  const elements = [];
  for (const el of found) {
    if (refs.length >= 150) break;
    if (!seen(el)) continue;
    const label = name(el);
    if (!label && !/^(input|textarea)$/i.test(el.tagName)) continue;
    refs.push(el);
    elements.push(`[${refs.length}] ${kind(el)} "${label}"`);
  }
  window.__nexus = refs;
  return {
    url: location.href,
    title: document.title,
    text: (document.body?.innerText || "").replace(/\n{3,}/g, "\n\n"),
    elements,
  };
})()
