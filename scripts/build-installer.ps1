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

# Builds the Windows installer. Needs the packaging tool once:
#   cargo install tauri-cli --version "^2" --locked
#
# Rust stores source paths inside the program. This swaps them for neutral names,
# so a shared installer does not carry the builder's user name.

$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE ".cargo" }

# The last matching rule wins, so the home folder goes first.
$flags = "--remap-path-prefix=$env:USERPROFILE=home",
         "--remap-path-prefix=$cargoHome=cargo",
         "--remap-path-prefix=$root=nexus",
         "-Clink-arg=/PDBALTPATH:%_PDB%"
$env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]0x1f

# Updates are signed with a key that is kept outside the repo. Whoever holds it
# can update every installed copy, so it is never committed or shared.
if (-not $env:TAURI_SIGNING_PRIVATE_KEY) {
    $key = Join-Path $env:USERPROFILE ".nexus-signing\updater.key"
    if (-not (Test-Path $key)) { throw "No signing key. See CONTRIBUTING.md." }
    $env:TAURI_SIGNING_PRIVATE_KEY = (Get-Content -Raw $key).Trim()
}

Push-Location (Join-Path $root "crates\nexus-app")
try {
    # Cargo reports progress on stderr, which Windows PowerShell would treat as failure.
    $ErrorActionPreference = "Continue"
    # --ci: never stop to ask for a key password.
    cargo tauri build --ci
    $ErrorActionPreference = "Stop"
    if ($LASTEXITCODE -ne 0) { throw "The build failed." }
} finally {
    Pop-Location
}

$program = Join-Path $root "target\release\nexus.exe"
$text = [Text.Encoding]::GetEncoding(28591).GetString([IO.File]::ReadAllBytes($program))
if ($text.IndexOf($env:USERNAME, [StringComparison]::OrdinalIgnoreCase) -ge 0) {
    throw "The program still contains your user name. Do not share it."
}

Get-ChildItem (Join-Path $root "target\release\bundle\nsis\*-setup.exe") | ForEach-Object {
    "{0}  {1:N1} MB" -f $_.FullName, ($_.Length / 1MB)
    "SHA-256  " + (Get-FileHash $_.FullName).Hash
}
