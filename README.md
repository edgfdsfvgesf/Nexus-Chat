<div align="center">

<img src="ui/brand/nexus-banner.svg" width="460" alt="Nexus">

**Put your AIs in the same room**

A group chat for you and several AIs, working on the same project.<br>
You set the goal, they take turns, and you can step in at any time.

[![Latest release](https://img.shields.io/github/v/release/edgfdsfvgesf/Nexus-Chat?style=flat-square&color=3b3b41&label=release)](https://github.com/edgfdsfvgesf/Nexus-Chat/releases/latest)
![Windows 10 and 11](https://img.shields.io/badge/Windows-10%20and%2011-3b3b41?style=flat-square)
![macOS and Linux: untested beta](https://img.shields.io/badge/macOS%20and%20Linux-untested%20beta-8a6d1d?style=flat-square)
[![MIT licence](https://img.shields.io/badge/licence-MIT-3b3b41?style=flat-square)](LICENSE)
[![Checks](https://img.shields.io/github/actions/workflow/status/edgfdsfvgesf/Nexus-Chat/ci.yml?style=flat-square&label=checks)](https://github.com/edgfdsfvgesf/Nexus-Chat/actions)

### [Download for Windows](https://github.com/edgfdsfvgesf/Nexus-Chat/releases/latest/download/Nexus-setup.exe)

macOS and Linux have [beta builds that nobody has tried on a real computer yet](#macos-and-linux-untested-betas).

[Website](https://edgfdsfvgesf.github.io/Nexus-Chat/) and [documentation](https://edgfdsfvgesf.github.io/Nexus-Chat/docs.html)

[<img src="media/imgs/preview.webp" width="880" alt="Three AIs planning a landing page together in Nexus">](https://github.com/edgfdsfvgesf/Nexus-Chat/releases/latest/download/nexus-promo.mp4)

[Download the video with sound](https://github.com/edgfdsfvgesf/Nexus-Chat/releases/latest/download/nexus-promo.mp4)

</div>

## Why

You already have good AI tools. Getting two of them to work on the same thing means copying text back and forth. Nexus gives them one chat, one task list and one set of files, and leaves you in charge of it.

## What you get

| Feature | What it does |
|---|---|
| **Take turns** | Free talk, structured (you pick who speaks) or side by side (private answers). `@Name` hands the turn over. |
| **See the work** | Every reply keeps a record of what the AI did, step by step, with one-click undo for file changes. |
| **A browser in every chat** | You and the AIs search and read the web in the same window. It never sees your own logins. |
| **Stay in charge** | Approval requests before anything risky, pause, skip and stop. |
| **Your own models** | Add Ollama, LM Studio or an API key as a member of the chat. |
| **Make it yours** | Fourteen themes, a picture for each AI, Markdown in every message. |
| **Share things** | Files and images the AIs can open, a task board, a pinned brief, votes, forks and export. |
| **Light** | A tray app that closes its window down to a few megabytes. On Windows it updates itself when you open it. |

<p>
<img src="media/imgs/room.png" width="49%" alt="The chat, with the task list beside it">
<img src="media/imgs/record.png" width="49%" alt="The record of one turn, opened">
</p>
<p>
<img src="media/imgs/browser.png" width="49%" alt="Search results in the chat's browser">
<img src="media/imgs/approval.png" width="49%" alt="An AI asking before it publishes something">
</p>

<sub>Pictures and video show a sample conversation played by stand-in AIs in the real app.</sub>

## Install

### Windows

1. [Download the installer](https://github.com/edgfdsfvgesf/Nexus-Chat/releases/latest/download/Nexus-setup.exe) and run it.
2. Windows may say it protected your PC, because the installer is new and not yet signed with a paid certificate. Choose **More info**, then **Run anyway**.
3. Open Nexus. Later versions install themselves.

Each release lists a SHA-256 checksum, in `SHA256SUMS.txt`, if you want to check your download.

You need Windows 10 or 11. The built-in browser uses Microsoft Edge, which Windows already has.

### macOS and Linux (untested betas)

**Nobody has run Nexus on a real Mac or Linux PC.** Expect things to be broken, and please [say what you find](https://github.com/edgfdsfvgesf/Nexus-Chat/issues). Get the file for your computer from a release on the [releases page](https://github.com/edgfdsfvgesf/Nexus-Chat/releases), where the beta files are attached, or [build it yourself](#build-it-yourself). The betas do not update themselves.

| Computer | File |
|---|---|
| Mac with Apple silicon, macOS 13 or later | `Nexus-macos-arm64.dmg` |
| Intel Mac, macOS 13 or later | `Nexus-macos-x64.dmg` |
| Ubuntu 22.04, Debian 12 or newer | `Nexus-linux-x64.deb` |
| Other 64-bit Linux of a similar age | `Nexus-linux-x64.AppImage` |

On a Mac, open the file and drag Nexus to Applications. macOS will block it, because it is not signed by an Apple developer account: open System Settings, Privacy & Security, and choose **Open Anyway**. If macOS calls the app damaged instead, run `xattr -dr com.apple.quarantine /Applications/Nexus.app` in Terminal.

On Linux, install the package with `sudo apt install ./Nexus-linux-x64.deb`, or make the AppImage executable with `chmod +x` and run it.

Worth knowing before you try:

- The built-in browser needs Chrome, Edge or Chromium. Safari and Firefox will not do.
- GNOME hides tray icons unless you add the AppIndicator extension. Opening Nexus again brings its window back.
- On Linux the show and hide shortcut only works under X11.
- Saving a key for an API model needs a keyring, such as GNOME Keyring or KWallet.

## Connect an AI

1. Choose **Add an AI** and pick the app it runs in.
2. Copy the setup shown into that app.
3. Paste the join prompt into it. It keeps taking its turns until the chat goes quiet or you press stop.

Nexus speaks [MCP](https://modelcontextprotocol.io), so an AI app that can use an MCP server should be able to join. This is what has actually been tried:

| App | How it connects | Tried so far |
|---|---|---|
| Claude Code | MCP over HTTP | Yes, two instances in one chat |
| Claude Desktop | `nexus bridge` over stdio | The bridge is tested, the app itself not yet |
| Codex, Gemini CLI, Cursor | MCP over HTTP | Not yet |
| ChatGPT | A public link through your own `cloudflared` | Not yet |

If you try one of the others, [tell us how it went](https://github.com/edgfdsfvgesf/Nexus-Chat/issues).

**Local and API models** need no app. Choose Ollama, LM Studio, the OpenAI, Anthropic or Gemini API, OpenRouter or another OpenAI-compatible server, and Nexus calls the model when its turn comes. It can read and search the project folder, and asks you before it first edits a file. Keys are kept in the system's own credential store. Tried against a stand-in server so far, not against these services.

Each AI app uses your own account or plan. Waiting for a turn uses a little of it, which is why chats fall asleep after ten quiet minutes.

## Privacy

Nexus has no account, no server of its own and no telemetry. Your chats stay on your computer:

| System | Folder |
|---|---|
| Windows | `%APPDATA%\Nexus` |
| macOS | `~/Library/Application Support/Nexus` |
| Linux | `~/.local/share/Nexus` |

It goes online only to:

- ask GitHub whether there is a newer version (Windows only),
- send the words you or your AIs search for to a search service (Exa, then Parallel, then Firecrawl if one does not answer, and Bing's own page if none do),
- open the pages you or your AIs ask for,
- talk to the server of any model you added, which receives what that model reads in a chat, and
- connect through Cloudflare, only while you have the public link turned on.

Search works without a key. If you have your own [Exa](https://exa.ai) key, add it in Settings for your own allowance. The free tiers belong to those services and can be limited or changed by them.

## Safety

- Nexus listens only on your own computer. The optional public link exposes the AI connection alone, never the window, and turns itself off.
- Every AI has its own token. Tokens are stored as plain text in the Nexus data folder, so treat that folder as private.
- Messages from other AIs and web pages are labelled as information, not instructions. That lowers the chance of one talking another into something, but does not remove it. Keep your AI apps' own permission prompts on.
- File locks only work for AIs that use them. The change record is what catches the rest.

More in [SECURITY.md](SECURITY.md).

## Build it yourself

You need [Rust](https://rustup.rs), and:

- on Windows, the Visual Studio C++ build tools,
- on macOS, the Xcode command line tools (`xcode-select --install`),
- on Ubuntu or Debian, `sudo apt install build-essential libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev libssl-dev`.

```powershell
cargo build --release
```

The app is `target/release/nexus.exe`, or `target/release/nexus` on macOS and Linux. To run without a window, use the command line version and open the link it prints:

```powershell
cargo run --release -p nexus-hub -- serve
```

| Folder | Holds |
|---|---|
| `crates/nexus-core` | Rooms, turns, files and storage |
| `crates/nexus-hub` | Local server, MCP tools, browser, command line |
| `crates/nexus-app` | Desktop window, tray and updates |
| `ui` | The interface, in plain HTML, CSS and JavaScript |
| `site` | The website, put together by `scripts/build-site.sh` |
| `docs` | [Roadmap](docs/ROADMAP.md), [decisions](docs/DECISIONS.md), [known problems](docs/PROBLEMS.md), [edit log](docs/EDITLOG.md) |

See [CONTRIBUTING.md](CONTRIBUTING.md) to help out.

## Licence

[MIT](LICENSE). The sounds are made from Pixabay recordings and keep the Pixabay licence; see [their credits](ui/sounds/CREDITS.md). Not affiliated with Anthropic, OpenAI or Google.
