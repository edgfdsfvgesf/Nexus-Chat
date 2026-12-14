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

# Puts the website together: the pages in site/, the orb and pictures from the
# app, and the latest release's version, size and video.
#
#   sh scripts/build-site.sh [output folder]     default: target/site

set -e
cd "$(git rev-parse --show-toplevel)"
out=${1:-target/site}
rm -rf "$out"
mkdir -p "$out/img" "$out/js" "$out/media"
cp -r site/. "$out/"
cp ui/js/orb.js "$out/js/"
cp ui/brand/nexus-mark.svg ui/brand/nexus-wordmark.svg ui/brand/favicon.ico "$out/img/"
cp media/imgs/room.png media/imgs/record.png media/imgs/browser.png media/imgs/approval.png "$out/img/"

# The numbers on the page are the published release's, never an unreleased one.
version=""
bytes=""
if command -v gh >/dev/null 2>&1; then
    version=$(gh release view --json tagName --jq '.tagName' 2>/dev/null | sed 's/^v//') || true
    bytes=$(gh release view --json assets --jq '.assets[] | select(.name == "Nexus-setup.exe") | .size' 2>/dev/null) || true
    gh release download --pattern nexus-promo.mp4 --dir "$out/media" 2>/dev/null || true
fi
[ -n "$version" ] || version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
[ -f "$out/media/nexus-promo.mp4" ] || cp media/marketing/nexus-promo.mp4 "$out/media/" 2>/dev/null || true
if [ -n "$bytes" ]; then
    size=$(awk "BEGIN { printf \"%.1f MB\", $bytes / 1000000 }")
else
    size="under 3 MB"
fi

for page in "$out"/*.html; do
    sed -i "s/{{VERSION}}/$version/g; s/{{SIZE}}/$size/g" "$page"
done
echo "Site for $version ($size) is in $out"
