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

# Builds, signs and publishes a release: the installer, its signature and the
# update feed that installed copies read on start-up.
#
#   ./scripts/release.ps1            build and publish the version in Cargo.toml
#   ./scripts/release.ps1 -DryRun    build and write the files, publish nothing
#
# Needs the GitHub command line tool, signed in, and the signing key
# (see CONTRIBUTING.md).

param([switch]$DryRun)

$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot
$repo = "edgfdsfvgesf/Nexus-Chat"

$version = [regex]::Match((Get-Content -Raw (Join-Path $root "Cargo.toml")), '(?m)^version\s*=\s*"([^"]+)"').Groups[1].Value
if (-not $version) { throw "No version in Cargo.toml." }
$tag = "v$version"

# The notes are this version's section of the change log.
$log = Get-Content -Raw (Join-Path $root "CHANGELOG.md")
$section = [regex]::Match($log, "(?ms)^## $([regex]::Escape($version))\b[^\n]*\n(.*?)(?=^## |\z)").Groups[1].Value.Trim()
if (-not $section) { throw "CHANGELOG.md has no section for $version." }

& (Join-Path $PSScriptRoot "build-installer.ps1")

$bundle = Join-Path $root "target\release\bundle\nsis"
$installer = Join-Path $bundle "Nexus_${version}_x64-setup.exe"
if (-not (Test-Path $installer)) { throw "No installer at $installer." }
if (-not (Test-Path "$installer.sig")) { throw "The installer was not signed." }

$out = Join-Path $root "target\release\publish"
New-Item -ItemType Directory -Force $out | Out-Null
# A copy under a name that never changes, so one link always gets the newest.
Copy-Item $installer (Join-Path $out "Nexus-setup.exe") -Force
Copy-Item $installer (Join-Path $out (Split-Path $installer -Leaf)) -Force

$feed = [ordered]@{
    version   = $version
    notes     = $section
    pub_date  = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
    platforms = @{
        "windows-x86_64" = @{
            signature = (Get-Content -Raw "$installer.sig").Trim()
            url       = "https://github.com/$repo/releases/download/$tag/$(Split-Path $installer -Leaf)"
        }
    }
}
# Without a byte order mark, which the updater cannot read.
[IO.File]::WriteAllText((Join-Path $out "latest.json"), ($feed | ConvertTo-Json -Depth 5))
[IO.File]::WriteAllText((Join-Path $out "notes.md"), $section)

$files = @(
    (Join-Path $out "Nexus-setup.exe"),
    (Join-Path $out (Split-Path $installer -Leaf)),
    (Join-Path $out "latest.json")
)
# Checksums, so a download can be compared with what was built.
$sums = $files | Where-Object { $_ -like "*.exe" } | ForEach-Object {
    "{0}  {1}" -f (Get-FileHash $_).Hash.ToLower(), (Split-Path $_ -Leaf)
}
$sumsFile = Join-Path $out "SHA256SUMS.txt"
[IO.File]::WriteAllLines($sumsFile, [string[]]$sums)
$files += $sumsFile
$video = Join-Path $root "media\marketing\nexus-promo.mp4"
if (Test-Path $video) { $files += $video }

if ($DryRun) {
    "Built $tag. Nothing was published. Files are in $out"
    return
}

gh release create $tag @files --repo $repo --title "Nexus $version" --notes-file (Join-Path $out "notes.md")
if ($LASTEXITCODE -ne 0) { throw "Publishing failed." }
