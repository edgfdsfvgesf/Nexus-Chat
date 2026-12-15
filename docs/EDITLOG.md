# Edit log

Newest first. Each entry: when, milestone, type, files, what and why, how it was checked, what's next.

## 2026-12-16: release 0.5.0
- Version 0.5.0 (`Cargo.toml`, `nexus-app/Cargo.toml`, change log section renamed from Unreleased). Built and signed with `scripts/release.ps1`; the installer, signature, update feed, checksums and the promo video are the release files.

## 2026-12-16: connecting AIs, glass backdrop, colour picker
- A live test with Claude Desktop and Codex showed that a new chat does not reach AIs that stopped looping. `poll` already re-binds a waiting AI to the newest chat, so the gap was the stop message that ends the loop. New `conversation.stay_parked` (off by default, test `stopped_chats_release_ais_unless_they_stay_parked`) keeps stopped or sleeping chats answering "keep calling wait_for_turn". Costs a little of the AI's plan while it waits; the setting says so.
- `newchat.js`: a green dot on each connected AI and a line with a Set up button for chosen AIs that are not connected. `chat.js`: when the AI holding the turn never joined and another is here, a banner offers Connect and "Let X go first" (`give`).
- Liquid glass backdrop (`appearance.backdrop`: colour, black, white or a `#rrggbb`, sanitised in `Settings::clamp`). `store.js` sets `data-wall` and `data-tone`; a plain colour turns the glass clear with dark text when it is light (`glass.css`). A colour input beside the accent swatches accepts any accent; the text on it follows its brightness.
- Checked: tests, clippy, and the glass theme in headless Edge on black, white and the picture at 1280 px (settings and a chat). Not checked: a custom colour through the native picker, and the real app.
- Not done: managed mode, where Nexus starts Claude Code or Codex itself for each turn. Raised above "Later" in the roadmap.

## 2026-12-16: YouTube channel
- The channel (Nexus Studio, @BuildWithNexus) was read in the browser: a 34 second video, one Short and the description, whose links are the site, the setup guide, the source and the issues page. The links point at the channel, not at single videos, so they do not go stale.
- Linked from the home page (under the video and in the questions), the footers of the home, documentation and changes pages, the README, and Settings, About. Nothing is loaded from YouTube; they are plain links, and the app opens them in the default browser.

## 2026-12-15: setup, think together, previews, easter egg, branding, demo
- First run: `views/welcome.js` (theme, how chats run, sound, bring your AIs) and `components/tour.js`; `General.welcomed` remembers it. Connecting Claude Code or Codex runs their own `mcp add` for you (`nexus-hub/src/install.rs`).
- Chats can be changed after they start (`engine/teamwork.rs`: rename, members, leave), with a folder picker (`folders.rs`, `components/folders.js`), saved teams, review rounds and a branch per task (`git.rs`). Models stream their replies and count usage against a token or dollar limit (`models/`, `usage.rs`).
- Think together (`start_thinking`, `reveal`, `chase_thinkers`): everyone answers privately at once, the answers are shown together, then turns resume. Naming an AI skips it; edits are refused during the round.
- File previews: `nexus-hub/src/preview.rs` serves a file with the right type and byte ranges, sealed with a content security policy; the interface has its own 3D reader and WebGL viewer (`models3d.js`, `viewer3d.js`) and a table, zip and page viewer (`preview.js`). A page runs in a sandboxed frame with no network.
- Fixes from a real test chat: Stop repeated its note; a shared file showed a raw id; folded sections, `#N` references and a typed folder path did nothing.
- Branding: the new mark now reaches the installer (header and side images, installer icon), the website (icon set, manifest, link preview card) and the app page.
- Easter egg: `js/retro/`, `css/retro.css`. The Konami code dials in over a synthesized modem (`retro/synth.js`), and the app becomes a grey desktop program with a taskbar, roster and door sounds when AIs come and go. The code works from an empty message box. Shut down from the Menu, or press the code again, to leave.
- Website: the real interface runs in the page against a scripted chat (`site/demo/mock.js`, built by `scripts/build-site.sh`), a comparison marked as an illustration, an explanation of the Windows warning, a FAQ, and a page of changes made from `CHANGELOG.md`.
- Review of the preview route: paths go through the project's existing checks (no `..`, no links out, credential files refused); a file asked for whole above 64 MB is now sent as its first 4 MB piece rather than read into memory.
- Promo video: remade with the new logo throughout. The intro is the real start-up animation, filmed frame by frame in headless Edge with a stepped clock; the end card is a page with the new wordmark; the new mark and wordmark are painted over the old ones in the title bar and sidebar of every app clip. The cut is rebuilt from `timeline.xml` (scale, centre and opacity per clip, checked against the old export at 30 to 41 dB PSNR) with the same soundtrack. The old file is kept beside it as `nexus-promo.old-logo.mp4` (ignored by git). The rest of the app footage is the earlier build, and the music was not re-timed to the new splash.
- Checked: unit and end-to-end tests, and every screen walked in headless Edge. The retro sounds were rendered offline and measured (no clipping, balanced levels); how they sound to a person has not been checked.
- Not covered: a model running on this computer was used briefly, then stopped for memory; no paid API; autostart and the installed app's update path.

## 2026-12-14: release 0.4.0
- Version 0.4.0 carries the models, pictures, themes, new logo and sounds to installed copies.
- The files are built with the release script's dry run, scanned for personal details, then published as scanned. The attached video was made before the new logo.

## 2026-12-14: local and API models, pictures, Markdown, fallback instruction
- `nexus-hub/src/models/` takes turns for models that have no app of their own, through the OpenAI chat API. They get the MCP tools that make sense, the chat's browser, and `nexus-core/src/project.rs`: list, read, search, write and edit inside the project folder, never credential files or `.git`, with one approval per chat before the first edit. Keys go to Windows Credential Manager (`keyring`), only travel over https or to loopback, and are dropped when the address changes. Redirects are off so a key cannot be forwarded.
- A picture per AI, cut to 128 px in the interface and checked by the core. Markdown rewritten, still building nodes only. A chat with no goal gets an opening note, and an AI with no instructions gets a default.
- Removing an AI now withdraws the approval it was waiting on.
- Checked: tests with a stand-in model server for the ask, write, reply path and an unreachable server; the same flow and the new fields walked in headless Edge.
- Not covered: no real model server or paid API has been called.

## 2026-12-14: new logo, start-up, sounds and themes
- The mark and wordmark are traced from the new artwork. The start-up breaks the mark into two halves that lock together, with a rotating line under it.
- Sounds: four ElevenLabs takes layered into `intro` and `open`, four Pixabay recordings for click, send, reply and approval. See `ui/sounds/CREDITS.md`.
- Liquid glass rebuilt (`glass.css`, `glass.js`: a displacement lens on the floating pieces). Ten more themes in `themes.css`, credited in `THIRD_PARTY.md`.
- Checked in headless Edge: splash frames, every theme, logo against the artwork, all sounds decode. Sounds judged by measurement and spectrograms, not by ear.
- Not covered: the promo video still shows the old logo.

## 2026-12-14: website critique and fixes
- Every page was reviewed as a first-time visitor. The app was three screens of animation down, the home page offered to copy a command with a placeholder token, and phones got unreadable screenshots and a Windows installer.
- The orb now gathers in under one screen of scrolling. A button jumps to the app. Phones see a cropped part of each screenshot, and visitors not on Windows copy the address for their PC.
- New screenshots without a stray mouse cursor, taken from the running app with scripted replies, and a separate cover for the video.
- Documentation: title before the section list, which folds on a phone; search highlights matches and `/` focuses it; copy buttons only on commands that run as written.
- Also: solid top bar, dark form controls and scrollbars, two corner sizes and an 8 point spacing step, a not-found page, link previews on both pages.
- Checked in headless Edge from 360 to 1440 wide, with reduced motion, keyboard, search, copy and tabs; no console errors or sideways scrolling.
- Not covered: other browsers and real phones.

## 2026-12-14: release 0.3.2
- Version 0.3.2 carries the recorded sounds to installed copies.
- The files are built with the release script's dry run, scanned for personal details, then published as scanned.

## 2026-12-14: recorded sounds
- The computed tones sounded synthetic, so `tones.js` is gone. `ui/sounds/` holds eight short files made from Pixabay recordings: one kalimba note (retuned and played at other pitches), a mouse click and air swooshes. About 125 kB.
- The start-up keeps its timing: air under the orb, five plucks while the dots gather, a chord as the mark settles. If the file is still loading at the first frame, it starts part way in to stay in step.
- Checked in headless Edge: all eight decode, both start-up sounds and the five events play, no errors; levels and clipping measured.
- Not covered: judged by measurement and spectrograms, not by ear.

## 2026-12-14: website and documentation
- `site/` holds a home page and a documentation page. `scripts/build-site.sh` adds the screenshots, brand files and the published release's version, size and video; `.github/workflows/pages.yml` publishes on a push to the site and on a new release.
- The orb and mark drawing moved from `splash.js` to `ui/js/orb.js`, so the app's start-up and the website draw the same thing. On the home page, scrolling gathers the orb into the mark.
- The documentation claims only what the code does, and says which AI apps have not been tried.
- Checked in headless Edge at phone, laptop and desktop sizes, with reduced motion, tabs, search and no console errors; the app's start-up timed the same before and after the move.
- Not covered: other browsers and real phones.

## 2026-12-13: start-up sound and a smoother start
- Drawing the orb took 13 ms a frame. What does not change is now worked out once and the waves come from sum formulas, so no pixel needs a sine or a new array: 4 ms.
- The clock starts after the app underneath is drawn and a slow frame holds it, not skips it. Dots fade at their threshold, each covers whole screen pixels, and the solid mark no longer sits 2 px off the dots.
- Two sounds, `intro` and `open`. A skip before the mark forms fades the music.
- Sounds no longer wait for a click where the web view already allows them.
- Checked in headless Edge: no frame over 25 ms at 100 Hz (the old drawing had 10); with the CPU slowed four times the 95th percentile went from 70 ms to 20 ms. Both sounds fired, and frames were looked at.
- Not covered: not heard or watched in the installed desktop app.

## 2026-12-13: release 0.3.0
- Version 0.3.0 carries the sounds, waiting buttons and tidier styles to installed copies.
- The files are built with the release script's dry run, scanned for personal details, then published as scanned.

## 2026-12-13: sounds, waiting buttons and a calmer finish
- Sounds are a few sine notes worked out in `ui/js/tones.js`, so no audio files ship. Messages chime from the live event stream; approvals, finished goals and dropped AIs follow the same switches as their notifications. Desktop notifications are silent, so nothing sounds twice.
- A click handler that returns a promise marks its button busy after 200 ms and ignores a second press until it finishes.
- Removed the overshooting eases, the glow on the turn marker, the sliding hover and the sparkle icon. Spacing moved to even steps and corners to four sizes.
- Checked in the running app: message, reply and approval sounds; volume and click switches saved; a slow button spins and runs once; no console errors.
- Not covered: the sounds have not been heard in the installed desktop app.

## 2026-12-13: promo video, screenshots and release files
- The app was filmed frame by frame with stand-in AIs, then cut in Premiere Pro (camera moves, title cards, its own soundtrack). The video ships with each release; screenshots and a short preview are in `media/imgs`.
- The release script also writes `SHA256SUMS.txt`.

## 2026-12-13: three faults found by filming the app
- The live browser view stayed blank for any viewer after the first (a redraw, a reload, switching chats): the previous screen cast was never ended. It is now restarted for each new viewer.
- The first page an AI opened could stay blank for 20 seconds: a screenshot asked for while the page is being replaced is never answered. It is now asked for again after 1.5 s.
- With the browser open, a long status line widened the chat under the panel and cut off text. The chat column is pinned to its space.
- Added the release script, change log, contributing and security pages, issue forms and a new README.

## 2026-12-13: matched the motion to the reference videos
- Turn: a band of dots led by the AI's colour, which forms a small hill when the reply lands.
- Record: the hill pours into a column beside the steps; pointing at a step lights its stretch.
- Start-up: the orb now has slanted ribbons of light, grain and a shadow that breaks it into dots.
- Split buttons part with a liquid neck. The task list has a segmented progress ring.
- Fixed: settings tabs went blank between 760 and 900 px wide; opening a record no longer scrolls it away.
- Checked in the running app: record open and hover, orb and gather, split, glass theme, ring, search results in the panel.

## 2026-12-13: search that holds up
- Word searches no longer scrape a search engine. They go to search services made for AIs (Exa, then Parallel, then Firecrawl), which need no account. A service that fails or hits its limit drops to the back of the line for a minute. Bing in the browser is the last resort only.
- Results show as a page of Nexus's own, so reading, clicking and going back work as on any page.
- Settings has an optional search key (exa.ai) for people who want their own allowance.
- Checked live: all three services answer from the app's code; four searches through the browser tools came back on topic in about a second; click and back work. Exa's keyless limit cuts in and out, and the fallback covered it.
- Left out: You.com (rate limited on the first try, and its terms restrict automated use). A custom or bundled browser would not have helped.

## 2026-12-13: browser, updates, motion, glass theme (0.2.0, not yet released)

- In-chat browser (headless Edge behind a public-internet-only proxy), its tools and its panel.
- Update check on every open (signed, from GitHub releases). Turn wave, step history, app motion,
  start-up animation, liquid glass theme, source banner (`scripts/add-header.sh`).
- Checked: workspace tests and clippy passed before the last small search and layout fixes; the hub
  builds after them. Chat, step records and browser panel seen working with stand-in AIs.

Left to do:

- Look at the narrow-layout fix, glass theme, start-up animation, live wave, approval card, settings.
- Rerun tests, clippy, fmt and `sh scripts/privacy-scan.sh --all`.
- `scripts/build-installer.ps1` must set the signing key (kept outside the repo) or the build fails.
- Try the updater against a local feed (`NEXUS_UPDATE_URL`, debug build).
- Screenshots, video, README, push, release 0.2.0, check the GitHub page.
- Known limit: search sites give the automated browser weak results for some wordings.

## 2026-12-13 · M8 · feat

**Files:** `scripts/build-installer.ps1`, `README.md`

**What:** A Windows installer (2.5 MB, per user, fetches WebView2 if missing). The script replaces source paths inside the program, then refuses to finish if the builder's user name is still there.

**Why:** A plain release build carried the user name hundreds of times.

**Checked:** Built the installer; no user name or home folder in the program.

**Not covered:** The installer has not been run.

## 2026-12-13 · M7 · change

**Files:** `ui/css/`, `ui/js/`, `crates/nexus-core/src/settings.rs`, `crates/nexus-app/src/main.rs`

**What:** The app is now black and neutral grey with a light grey accent. Themes are Black, Grey and Dusk (the first NEXUS palette, with its ridgelines). The window paints dark from the first frame.

**Why:** The new direction for the look.

**Checked:** Chat, Appearance settings and new chat in the browser; tests pass. Found and fixed an invisible knob on switches that were on.

**Next:** Motion, the start-up animation, a liquid glass theme and a browser inside each chat.

## 2026-12-13 · M3, M8 · fix

**Files:** `crates/nexus-core/src/engine/`, `crates/nexus-hub/src/bridge.rs`, `ui/js/`

**What:** `mark_done` now works right after a message. The done note no longer follows a stray "everyone has passed". Imported chats drop approval and change cards, which could otherwise share or read a local file. The bridge retries while Nexus restarts. PDFs are no longer shown as raw text. The MCP library is pinned exactly.

**Checked:** New tests for the done flow and for imports; 19 tests pass, lint is clean.

## 2026-12-13 · M8 · feat

**Files:** `crates/nexus-app/`

**What:** Desktop window with custom title bar, tray menu, single instance, start with Windows, Ctrl Alt N, notifications. Closing to the tray frees the window.

**Checked:** Drove the real window over its debug port: sign-in, maximise, close to tray, reopen, second launch. Release build: 7.6 MB, window loaded in 1.5 s, 225 MB open, 6 MB in the tray.

**Not covered:** Autostart, the shortcut, the tray menu and notifications have not been tried by hand. No installer yet.

## 2026-12-13 · M3, M5, M6, M7 · feat

**Files:** `ui/`

**What:** The demo's screens rebuilt as ES modules on the live hub. Settings that did nothing in the demo were left out.

**Checked:** In the browser at 1280×800 and 640×760 with scripted AIs on the real MCP endpoint: approval, vote, changes viewer, sending, search, settings, dashboard, connect screen, new chat. Then two real Claude Code instances wrote a two-line poem, one line each, with file locks, and stopped by themselves once the chat went quiet.

**Bugs found and fixed:** newest message hidden behind the composer; change cards repeated their text; dashboard redrew every 15 seconds; titles cut mid-word; connection status squeezed.

## 2026-12-13 · M0, M1, M2, M4 · feat

**Files:** `Cargo.toml`, `crates/nexus-core/`, `crates/nexus-hub/`, `scripts/`, `.github/`

**What:** The core (turns, storage, locks, snapshots, safety checks) and the hub (REST, live events, 21 MCP tools, stdio bridge, public link, command line), plus the privacy check and CI.

**Checked:** Turn-rule and safety tests; end-to-end tests over HTTP, including wrong tokens, other websites, a forged host name and the bridge.

**Not covered:** The public link has not been started against real `cloudflared`. CI has not run.

**Next:** Try the other AI apps, then the installer.

## 2026-12-13 · Demo · fix

**Files:** `demo/css/chat.css`, `demo/js/chat.js`

**What:** A quoted reply is now marked with a small reply icon instead of a side border, which read as generic.

**Checked:** Sent a threaded reply in the browser and confirmed the icon and text render, with no errors.

## 2026-12-13 18:33 · Demo · feat

**Files:** `demo/`, `docs/`, `.gitignore`

**What:** A clickable prototype of the planned app: chat with scripted AI turns, turn controls, task board, pinned brief, files, team, approval gate, vote, diff and file viewers, search palette, new chat, dashboard and eleven settings tabs.

**Why:** To agree on the look and behaviour before building the Rust app.

**Changed from the plan:** The brand now comes from the first NEXUS (mark, wordmark, dusk palette, wallpaper), not from `offload`. Auto-typing into other apps is dropped.

**Checked:** Served locally and driven in a browser at 1280×800 and 640×760: scripted run through approval, vote and completion; diff viewer; settings search; new chat screen; dashboard; connection test; @mention, side by side and structured turns. No console errors on the last pass.

**Bugs found and fixed:** timeline did not stay at the newest message; an unpicked AI could take the first turn of a new chat; nested lists rendered as `[object HTMLDivElement]`; connect card was squeezed.

**Not covered:** Nothing talks to a real AI. Buttons such as export, attach and update show what they would do. Text size has no effect with compact spacing. The demo's New chat always plays the same sample script.

**Next:** Feedback on the demo, then M0.
