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

# Starts a built Nexus, gives it time, takes a picture of the screen and checks
# that it is still running and answering. Used by the macOS and Linux builds.
# Usage: smoke.sh <program> <picture.png>
set -eu

NEXUS_HOME=$(mktemp -d)
export NEXUS_HOME

"$1" &
app=$!
sleep 25

case "$(uname)" in
    Darwin) screencapture -x "$2" || echo "No picture could be taken." ;;
    *) import -window root "$2" || echo "No picture could be taken." ;;
esac

kill -0 "$app" || { echo "Nexus stopped by itself."; exit 1; }
code=$(curl -s -o /dev/null -w '%{http_code}' http://127.0.0.1:7777/ || true)
[ "$code" != "000" ] || { echo "Nexus is not answering."; exit 1; }
echo "Running and answering with $code."

kill "$app"
wait "$app" || true
sleep 3
