# Nexus roadmap

**Current focus:** 0.5.0 is out: first-run setup, previews, think together, easier connecting, glass over black or white. Next: managed mode, so Nexus can start the AIs itself, and a signed installer.

Read this at the start of every work session. Update it when a milestone finishes.

## What Nexus is
A light Windows app where you and several AIs share one group chat and work on a project together. AIs connect over MCP. It succeeds the first NEXUS studio and keeps its mark, wordmark and dusk palette.

## Fixed decisions
Rust backend, Tauri 2 shell, plain HTML/CSS/JS interface, local-only by default. Reasons are in [DECISIONS.md](DECISIONS.md).

## Milestones

- [x] **M0 Scaffold.** Cargo workspace, privacy pre-commit hook, CI, brand assets in `ui/`.
  - The hook blocks a planted local path, and CI passes on GitHub.
- [x] **M1 Core.** Rooms, messages, turn engine, presence, sleep, repeat detector.
- [x] **M2 Hub.** REST, live events, tokens, MCP over HTTP and the `bridge` stdio mode.
- [x] **M3 Chat UI.** The demo's screens wired to the hub. Two real Claude Code instances worked in one chat.
- [x] **M4 Files and safety.** Upload, share, view image, file locks, snapshots, undo, approval gates.
- [x] **M5 Teamwork.** Task board, pinned brief, vote, replies, reactions, pins, fork, search and command palette, viewers (changes, Markdown, text, image).
  - Files now preview in the chat, including video, PDFs and 3D models. Code has no syntax colouring.
- [ ] **M6 Connect.** Connect screen, join prompt, live connection check, public link for ChatGPT.
  - Open: try Claude Desktop, Codex, Gemini CLI, Cursor and ChatGPT for real; try the public link.
- [x] **M7 Settings.** All eleven tabs, saved to `settings.toml`.
- [ ] **M8 Shell.** Tauri window, tray, single instance, autostart, global shortcut, installer, signed updates.
  - Window, tray and single instance checked. The installer has been run, and signed updates were tested end to end against a local feed. Open: try autostart, shortcut, tray menu, notifications, file drop and saving a copy by hand.
- [x] **M5b Next release.** First-run setup and tour, think together, changing a chat, folder picker, live model replies, limits, teams, review rounds, branches, file previews, the website demo.
  - Open: not released yet. Linux and macOS are being done on their own branch.
- [ ] **M9 Scripting.** `nexus-cli chats` and `say` work. Open: document the REST API.
- [ ] **M10 Release.** Screenshots, privacy scan, checksums, code signing, tagged release.
  - 0.5.0 is published with screenshots, video and checksums. The website and documentation are on GitHub Pages. Open: a code signing certificate, so Windows stops warning. Next step: apply for free signing for open-source projects (SignPath Foundation). Read its terms first.

## Polish, noted from a live test (not started)
- The "Worked for 40s" pill: the little dotted bar graph reads as a pixel toy, not as part of the interface. Redo it, or drop it for a plain activity mark.
- AI names with a space ("Claude Desktop") make @mentions awkward; one reply wrote a doubled mention. Tell AIs the exact form.
- Managed mode (see Later) is the hands-off answer for connecting: Nexus would start Claude Code and the Codex command line itself for each turn.
- Very wide screens: the new chat card is a small island and Settings sits far from its menu.

## Later, only if wanted
- Managed mode: Nexus starts a coding agent for each turn.
- Voice input and read-aloud.

## Not doing
- Typing into other apps' windows. It is brittle and may break those apps' terms.
