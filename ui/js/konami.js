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

// Listens for a sequence of keys typed anywhere. In a text field it only counts
// while that field is empty, so an open message box doesn't hide it, and the
// letters it typed are taken back out.

const CODE = ["ArrowUp", "ArrowUp", "ArrowDown", "ArrowDown", "ArrowLeft", "ArrowRight", "ArrowLeft", "ArrowRight", "b", "a"];

export function onKonami(run) {
  let typed = 0;
  let field = null;
  addEventListener("keydown", (event) => {
    const target = event.target.closest?.("input, textarea, select, [contenteditable]");
    const free = !target || ("value" in target && (typed ? target === field : target.value === ""));
    if (!free || event.ctrlKey || event.metaKey || event.altKey) {
      typed = 0;
      return;
    }
    const key = event.key.length === 1 ? event.key.toLowerCase() : event.key;
    typed = key === CODE[typed] ? typed + 1 : key === CODE[0] ? 1 : 0;
    if (typed === 1) field = target;
    if (typed === CODE.length) {
      typed = 0;
      // The B and A land in the box after this key press; take them out then.
      if (field && field.value !== undefined) setTimeout(() => {
        if (field.value.toLowerCase() === "ba") {
          field.value = "";
          field.dispatchEvent(new Event("input", { bubbles: true }));
        }
      });
      run();
    }
  });
}
