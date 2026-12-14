# Decisions

| # | Decision | Why |
|---|---|---|
| 1 | Rust for the backend | Small, fast, one binary. |
| 2 | Tauri 2 instead of Electron | Uses the WebView2 already in Windows, so the app is one 7.6 MB file. |
| 3 | No front-end framework or build step | Less to install, and the code reads as written. |
| 4 | AIs connect over MCP and wait for their turn | MCP cannot push to a model, so each AI long-polls. |
| 5 | Stateless MCP sessions, identity from the token | A restart of Nexus does not strand connected AIs. |
| 6 | File locks are advisory, backed by snapshots | Nexus cannot intercept another program's writes. Undo covers mistakes. |
| 7 | The interface keeps the first NEXUS brand | Mark and wordmark. Colours are black and grey; the dusk palette and ridgelines remain as a theme. |
| 8 | Chat first | Tasks, brief, files and team sit inside the conversation. |
| 9 | Managed mode must use the CLI's own sign-in | Strip `ANTHROPIC_API_KEY` from the child process only, so a subscription is used and the user's system setting is left alone. |
| 10 | Closing to the tray destroys the window | The web view is most of the memory: about 225 MB open, 6 MB in the tray. Unsent text is kept. |
| 11 | The window loads the hub's own address | One interface for the app and the browser, with a single sign-in check. |
| 12 | Tokens are stored in plain text in the data folder | Anything running as you could read an encrypted copy's key too. The README says to keep the folder private. |
| 13 | Imported chats lose approval and change cards | Those cards name files on the computer, so a shared export must not carry them. |
| 14 | Show and hide with Ctrl Alt N | Ctrl Alt Space is already Claude Desktop's quick entry. |
| 15 | Search goes to search services made for AI (Exa, Parallel, Firecrawl), not a scraped search page | Search engines turned the built-in browser away or returned weak results. These answer without an account; an Exa key is optional. |
| 16 | The built-in browser is the installed Edge, not a downloaded one | Nothing extra to download or keep patched. |
| 17 | macOS and Linux ship as untested betas with the updater off | Signing updates for them means putting the key where the build runs, which is the owner's call. |
| 18 | On macOS and Linux a small shell ends the browser with Nexus | There are no job objects there. The shell waits on a pipe that closes however Nexus ends. |
| 19 | Each sound ships as Ogg and MP3 | Older macOS web views cannot read Ogg. MP3 adds about 130 kB. |
