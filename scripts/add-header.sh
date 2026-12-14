#!/bin/sh
# Puts the banner in scripts/header.txt at the top of every source file that lacks it.
# Run it after adding a file.

cd "$(git rev-parse --show-toplevel)" || exit 1
banner=scripts/header.txt
mark="Put your AIs in the same room"

git ls-files --cached --others --exclude-standard -- '*.rs' '*.js' '*.css' '*.html' '*.sh' '*.ps1' 'scripts/hooks/*' |
while read -r file; do
    head -n 30 "$file" | grep -qF "$mark" && continue
    new="$file.new"
    case "$file" in
        *.rs | *.js) { sed 's|^|// |' "$banner"; echo; cat "$file"; } >"$new" ;;
        *.css) { echo '/*'; cat "$banner"; echo '*/'; echo; cat "$file"; } >"$new" ;;
        # The doctype has to stay first.
        *.html) { head -n 1 "$file"; echo '<!--'; cat "$banner"; echo '-->'; tail -n +2 "$file"; } >"$new" ;;
        *.ps1) { sed 's|^|# |' "$banner"; echo; cat "$file"; } >"$new" ;;
        # So does the interpreter line of a shell script.
        *) { head -n 1 "$file"; sed 's|^|# |' "$banner"; echo; tail -n +2 "$file"; } >"$new" ;;
    esac
    cat "$new" >"$file" && rm "$new"
    echo "$file"
done
