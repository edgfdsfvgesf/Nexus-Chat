#!/bin/sh
#  _____                                                                  _____
# ( ___ )                                                                ( ___ )
#  |   |~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~|   |
#  |   |      ***** *     **                                              |   |
#  |   |   ******  **    **** *                                           |   |
#  |   |  **   *  * **    ****                                            |   |
#  |   | *    *  *  **    * *                                             |   |
#  |   |     *  *    **   *           ***    ***  **   ****       ****    |   |
#  |   |    ** **    **   *    ***   * ***  **** * **    ***  *  * **** * |   |
#  |   |    ** **     **  *   * ***     *** *****  **     ****  **  ****  |   |
#  |   |    ** **     **  *  *   ***     ***  **   **      **  ****       |   |
#  |   |    ** **      ** * **    ***     ***      **      **    ***      |   |
#  |   |    ** **      ** * ********     * ***     **      **      ***    |   |
#  |   |    *  **       *** *******     *   ***    **      **        ***  |   |
#  |   |       *        *** **         *     ***   **      **   ****  **  |   |
#  |   |   ****          ** ****    * *       *** * ******* ** * **** *   |   |
#  |   |  *  *****           ******* *         ***   *****   **   ****    |   |
#  |   | *     **             *****                                       |   |
#  |   | *                                                                |   |
#  |   |  **                                                              |   |
#  |___|~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~|___|
# (_____)                                                                (_____)
#                                 Put your AIs in the same room

# Fails if a file that would be published holds a local path or a key.
# Usage: privacy-scan.sh --staged | --all
# Put extra private words (one pattern per line) in .privacy-patterns, which is not committed.

cd "$(git rev-parse --show-toplevel)" || exit 1

if [ "$1" = "--staged" ]; then
    files=$(git diff --cached --name-only --diff-filter=ACMR)
else
    files=$(git ls-files --cached --others --exclude-standard)
fi

patterns='[A-Za-z]:[\\/]+Users[\\/]+[A-Za-z0-9._-]+|/(Users|home)/[a-z0-9._-]+/|BEGIN [A-Z ]*PRIVATE KEY|ghp_[A-Za-z0-9]{30}|sk-[A-Za-z0-9_-]{32}|AKIA[0-9A-Z]{16}'

status=0
for file in $files; do
    [ -f "$file" ] || continue
    case "$file" in scripts/privacy-scan.sh) continue ;; esac
    if grep -InE "$patterns" "$file" /dev/null; then
        status=1
    fi
    if [ -f .privacy-patterns ] && grep -IniE -f .privacy-patterns "$file" /dev/null; then
        status=1
    fi
done

[ "$status" -eq 0 ] || echo "Privacy check failed: remove the lines above before publishing."
exit $status
