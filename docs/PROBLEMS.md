# Known problems and their fixes

| Problem | Fix | Milestone |
|---|---|---|
| Clients handle MCP differently; some don't show images returned by tools | Connection test records what each client can do. `view_image` returns the image plus a text fallback (size, description, path). Tool schemas stay flat and simple. | M2, M6 |
| Large files exceed tool result limits | `read_file` returns chunks with an offset, and says how to get the next one. | M4 |
| A long loop fills the model's context and it forgets the rules | Every `wait_for_turn` result carries a short rules reminder. `join_room` can be called again for a compact summary. | M2 |
| AIs pass politeness back and forth forever | Repeat detector, reply cap per human message, and `pass_turn` as a normal move. | M1 |
| Restarting Nexus breaks connections | Stateless MCP, all state on disk, the bridge retries. | M2 |
| Claude Desktop's config can live in two places | Open. The connect screen points at the app's own "Edit config" button, which opens the right one. | M6 |
| Some Windows 10 machines lack WebView2 | The installer fetches Microsoft's WebView2 bootstrapper. | M8 |
| SmartScreen warns about unsigned apps | Publish SHA-256 checksums and apply for free open-source code signing. Until then the README explains the warning. | M10 |
| Tokens leak through logs or URLs | Header auth by default; a URL key only where a client has no other option; keys are redacted from logs and can be revoked. | M2 |
| The Rust MCP crate is young | Pin the exact version, keep it behind a thin adapter, and test the tool contract. | M2 |
| "Nexus" is a common name | The app stays Nexus. The repository gets a longer name, chosen before publishing. | M10 |
| Auto-typing into apps could break their terms | Dropped from the roadmap. | - |
| Free search can be limited, changed or withdrawn, and the services' terms do not speak to an app like this | Three services with failover, then a search engine's page; users can add their own Exa key. Review their terms before growing. | M10 |
| A release build carries the builder's user name | `scripts/build-installer.ps1` remaps source paths and checks the result. | M8 |
| GNOME shows no tray icons without an extension, so a window closed to the tray seems gone | A second launch shows the window. The README says so. | M11 |
| Global shortcuts do not reach apps under Wayland | Open. The README says it works under X11 only. | M11 |
| macOS blocks apps not signed by an Apple developer account | Ad-hoc signature, and the README gives the steps. A paid account would remove them. | M11 |
| A snap browser cannot write to Nexus's hidden data folder | Its throwaway profile goes in the snap's own folder. | M11 |
| Private details reach a public repo | Pre-commit and CI scan for local paths and usernames. Commits use a GitHub no-reply address, set before the first commit. | M0 |
