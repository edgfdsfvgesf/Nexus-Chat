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
cp media/imgs/*.png "$out/img/"
cp ui/brand/nexus-icon.svg "$out/img/favicon.svg"

# The demo is the app's own pages and scripts, run against a scripted stand-in
# for the local server (site/demo/mock.js). Its paths are made relative so it
# works from a folder of the site.
mkdir -p "$out/demo"
cp -r ui/css ui/js ui/brand "$out/demo/"
find "$out/demo" -name '*.js' ! -name mock.js -exec sed -i -E -f scripts/demo.sed {} +
sed -E -f scripts/demo.sed ui/index.html \
    | sed 's#<script type="module" src="js/main.js">#<script src="mock.js"></script>\n  &#; s#<title>.*</title>#<title>Nexus demo</title>#' > "$out/demo/index.html"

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

# The changes page is CHANGELOG.md, turned into HTML.
awk '
function esc(t) { gsub(/&/, "\\&amp;", t); gsub(/</, "\\&lt;", t); gsub(/>/, "\\&gt;", t); gsub(/`([^`]*)`/, "<code>&</code>", t); gsub(/<code>`/, "<code>", t); gsub(/`<\/code>/, "</code>", t); return t }
function stop() { if (inlist) { print "    </ul>"; inlist = 0 } }
/^## / { stop(); print "    <h2>" esc(substr($0, 4)) "</h2>"; next }
/^- /  { if (!inlist) { print "    <ul>"; inlist = 1 } print "      <li>" esc(substr($0, 3)) "</li>"; next }
/^# /  { next }
NF     { stop(); print "    <p>" esc($0) "</p>" }
END    { stop() }
' CHANGELOG.md > "$out/changelog.part"
awk -v part="$out/changelog.part" '/\{\{CHANGELOG\}\}/ { while ((getline line < part) > 0) print line; next } { print }' "$out/changelog.html" > "$out/changelog.tmp"
mv "$out/changelog.tmp" "$out/changelog.html"
rm "$out/changelog.part"

for page in "$out"/*.html; do
    sed -i "s/{{VERSION}}/$version/g; s/{{SIZE}}/$size/g" "$page"
done
echo "Site for $version ($size) is in $out"
