# Changelog

All notable changes to GodTerm are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions
follow [Semantic Versioning](https://semver.org/). The release workflow
copies the section for a tag into the GitHub release notes.

## [Unreleased]

## [0.5.10] - 2026-12-10

Platforms: macOS (Apple silicon and Intel, universal), Linux (x86_64 and aarch64), Windows (x64), and iOS (TestFlight Build 18).

### Added
- **Desktop GUI by default on macOS**: fresh installs now enable the web/GUI backend by default (`web.enabled = true`, `app_mode = "auto"` → GUI), and the notarized DMG/Homebrew `GodTerm.app` now ships the native Cocoa/WKWebView desktop app instead of launching Terminal/iTerm TUI (switchable back to TUI anytime via Settings → **GodTerm.app launch mode**).
- **Local Model Manager & Hugging Face Hub Search (macOS, Linux, Windows, iOS)**: switch active local models from a dropdown in **Qwen4 Options**, browse platform-aware curated catalogs (MLX on Apple Silicon; GGUF/vLLM on Linux & Windows), search Hugging Face Hub live ranked by trending/downloads/likes with RAM-fit badges and 1-click download/delete, configure an optional private (`0600`) Hugging Face Read Token with direct `Create Read Token` link, and track per-model usage history & reliability scorecards (success %, OOM aborts, tok/s, cache hits).
- **Cross-OS Clickable CLI Terminal Links**: plain click on any plain URL or OSC-8 hyperlink in the agent terminal or shell drawer opens a confirmation popover (`Open` / `Copy URL` / `Cancel`); `⌘+Click` (macOS) or `Ctrl+Click` (Linux/Windows) opens immediately in the OS default browser via a validated, non-shell `open_url` backend (plus native `WKWebView` bridge on macOS).
- **Compact Tab Menu & Reliable Same-Account Duplicate / Fork**: streamlined the ~25-row tab menu into a compact 13-row menu with a 4-action quick bar and submenus (`Appearance`, `Move / Copy`, `Reload / Reopen`, `Browser & Route`, `Open & Copy`), added cross-OS `open_folder` / `open_desktop`, and fixed same-account & cross-account duplication with a custom session name prompt, independent UUID session cloning, and automatic focus on the new tab.
- **Session-Expiry Detection & 1-Click Re-login (Desktop & iOS)**: detects expired/logged-out CLI sessions (`Login reached its time limit · Please run /login`, expired OAuth tokens, etc.) and shows an actionable **Re-login** banner & sidebar/card badges with guided OAuth flow and `/login` fallback.
- **Email-First Account Identifiers (Desktop & iOS)**: displays account email directly as the primary identifier when no custom nickname is set, making account nicknames optional while preserving screen-sharing privacy mode (`Hide emails`).
- **Chat Image Previews & Full-Session History Gallery (Desktop & iOS)**: renders server-side resized & compressed thumbnail previews (`/api/chat-image?w=...&q=...` with 32 MB LRU cache) for user- and agent-shared images inside chat bubbles, plus a full-screen lightbox & session gallery (`tab_images`) with **`All` | `User` | `Agent`** filter toggle, zoom, and filmstrip navigation.
- **iOS Full Parity (Build 18)**: brings `TabActionsSheet` (Duplicate with name & same/other account picker, Move, Pin/Unpin, Reload/Reopen, Send Esc/Ctrl-C, Copy Path/Session ID), **all 7 providers** displayed (logged-out/unconfigured sorted last & greyed out with in-app **Add Account & Sign-In**), tiered compressed image previews & gallery, session-expiry re-login, verified prompt delivery with auto-retry, recent-buffer CLI snapshot, and tap-away / interactive scroll keyboard dismissal.

### Fixed
- **macOS `godterm install` preserving Apple-notarized Developer ID signatures**: stopped `sign_binary_stable` from overwriting already-signed `Developer ID Application` release binaries with a local Xcode certificate (which stripped Hardened Runtime & Apple notarization and could trigger macOS Gatekeeper's malware warning), and stripped AppleDouble (`._*`) resource forks from macOS CLI release zips (`ditto --norsrc`).
- **Reliable prompt queuing, background task status & iOS CLI redraws**: serialized per-tab prompt deliveries with failure tracking & retry, fixed Antigravity idle rating bars and background processes falsely reporting as `Working`, and prevented embedded iOS `WKWebView` resize storms & full-history CLI reloads.
- **Cross-OS Qwen4 readiness**: propagated active selected model (`QWEN4_MODEL`) and optional `HF_TOKEN` to Linux/Windows launcher scripts, added `.gguf` local model detection and `ollama` fallback, silenced Windows console windows (`CREATE_NO_WINDOW`) with file logging, and fixed Windows `-Dwarnings` compilation.
- **Same-account duplicate & `reopen_tab` edge cases**: fixed single-tab overwrite in `move_tab_now`, allowed `Conflict::NewId` same-directory session cloning in `session_ops::copy_session`, and made `reopen_tab` focus already-running tabs cleanly.

## [0.5.9] - 2026-12-06

Platforms: macOS (Apple silicon and Intel, universal), Linux (x86_64 and aarch64) and Windows (x64; built on GitHub Actions). The Windows installer and zip are not code signed, so SmartScreen will warn: click More info, then Run anyway.

### Added
- **Working timeframe sub-filter (`Now · 15m · 3h · 6h · 24h · 3d · 7d · 30d · Custom`)**: selecting the **Working** chip in the sidebar (and native iOS app) now reveals a compact timeframe strip to see recently active tabs alongside tabs working right now.
- **Universal `Send Now` & `Interrupt & Send Now` across all harnesses**: added `mode: "now"` (with automatic `Alt+M` immediate delivery on busy Antigravity tabs) and `mode: "interrupt"` (`Esc` + immediate submit) to `send_prompt` and `manage_queue`, accessible via long-press / right-click on the Send button (with a subtle busy indicator) in web Terminal, web Reader Chat, and native iOS.
- **Settings → Local MLX / oMLX & per-tab Qwen4 Options pill**: moved global Qwen4/oMLX controls into **Settings → Local MLX / oMLX** and a clean per-tab `Qwen4 Options ▾` pill in the bottom status bar on Qwen tabs, replacing the permanent sidebar drawer and `WKWebView`-blocked `window.confirm()` reload dialog with an inline confirmation.
- **Native iOS OLED Liquid-Glass Chat & Assistant UI (Build 5)**: refreshed iOS Chat and Assistant with pure OLED black surfaces, floating Liquid-Glass header/composer capsules, compact inline Tabs header, live Queued Messages tray in Chat mode, bottom-anchored scroll + floating Scroll-to-Bottom button, and native `Qwen4OptionsSheet`.

### Fixed
- **False-positive `active now` / `15m` activity on idle and resumed tabs**: computed `active_at` from each harness's real last `user`/`assistant` transcript turn (skipping Claude `--resume` housekeeping trailers like `bridge-session`, `cost-state`, and `api-request-route`), ignored transient startup spinners during the first 25s after spawning, and stopped defaulting missing `active_at` to "now" on iOS.
- **Duplicated `Send` button in mobile Terminal mode**: hid `#b-ksend` when the local quick-message composer (`#mcomp`) is visible.

## [0.5.8] - 2026-12-05

Platforms: macOS (Apple silicon and Intel, universal), Linux (x86_64 and aarch64) and Windows (x64; built on GitHub Actions). The Windows installer and zip are not code signed, so SmartScreen will warn: click More info, then Run anyway.

### Added
- **Toggleable `Looped-Qwen4-35B-A3B` Recurrent Depth & Sidebar `Qwen4 Options` Drawer**: added a collapsible **`Qwen4 Options`** toggle bar directly under the Qwen row above the bottom dock (and mirrored inside the Qwen4 modal) to view and toggle local Qwen4 model add-ons and runtime settings in one click — including **Looped Depth (`Off` / `T=2` / `T=3`)** with automatic 23 MB sidecar download (`sliderforthewin/Looped-Qwen4-35B-A3B`), live hot-toggle **LoopCD-Hidden (`ω=0.15`)**, **MTP Speculative Decode**, **TurboQuant 4-bit KV Cache**, **PLE SSD Offload**, **Memory Guard tier (`Safe` / `Balanced` / `Aggressive`)**, and **Apply & Reload oMLX** (`qwen4_set_options`).

## [0.5.7] - 2026-12-04

Platforms: macOS (Apple silicon and Intel, universal), Linux (x86_64 and aarch64) and Windows (x64; built on GitHub Actions). The Windows installer and zip are not code signed, so SmartScreen will warn: click More info, then Run anyway.

### Fixed
- **macOS `GodTerm.app` DMG & Homebrew Cask launcher collision on case-insensitive APFS**: renamed the bundled CLI inside `GodTerm.app/Contents/MacOS/` from `godterm` to `godterm-cli` (updating `launch.sh`, `run.sh`, the Homebrew Cask `binary` target, and the self-updater) so copying the CLI during packaging never overwrites `Contents/MacOS/GodTerm` (the app launcher).

## [0.5.6] - 2026-12-04

Platforms: macOS (Apple silicon and Intel, universal), Linux (x86_64 and aarch64) and Windows (x64; built on GitHub Actions). The Windows installer and zip are not code signed, so SmartScreen will warn: click More info, then Run anyway.

### Fixed
- **Shared tab shell hanging on a blinking cursor with Unicode prompts**: fixed a multi-byte UTF-8 byte-slice panic in `redact_line()` and `strip_ansi()` (`src/tab_shell.rs`) that crashed the shell PTY reader thread on prompts containing Unicode icons (e.g. Starship / Oh-My-Zsh `➜`, `❯`, `⚡`), and ordered WebSocket snapshot replies strictly before live PTY subscription so `term.reset()` never clears an initial prompt.

## [0.5.5] - 2026-12-04

Platforms: macOS (Apple silicon and Intel, universal), Linux (x86_64 and aarch64) and Windows (x64; built on GitHub Actions). The Windows installer and zip are not code signed, so SmartScreen will warn: click More info, then Run anyway.

### Added
- **Drag-and-drop conversations across accounts & providers (with 1-click Undo)**: drag any tab in the sidebar onto another account group or onto any provider icon in the bottom-left dock (Claude, Antigravity, Codex, Grok, Cursor, OpenCode, Qwen4) to move or hand off the conversation — with live `Move here` / `Handoff here` drop highlights and a 12-second **Undo** toast to revert immediately if dropped by mistake.

### Fixed
- **Archiving Antigravity & un-integrated CLI tabs without a saved session ID**: `archive_plan_for` now refreshes session detection before checking blockers, and the web UI offers a clean **Close tab** confirmation instead of retrying `archive_tabs(force=true)` into a hard-block error toast when a running tab has no resumable conversation ID yet.

## [0.5.4] - 2026-12-04

Platforms: macOS (Apple silicon and Intel, universal), Linux (x86_64 and aarch64) and Windows (x64; built on GitHub Actions). The Windows installer and zip are not code signed, so SmartScreen will warn: click More info, then Run anyway.

### Added
- **Multiple Named Shells per Tab (up to 4)**: open, switch, double-click to rename, and close multiple persistent PTY shells inside any tab (`Shell 1`, `Server`, `Tests`, `+`), mirrored in `tab_terminal` MCP actions (`new_shell`, `list_shells`, `rename_shell`, `shell_id`).
- **1-Click `Ask Agent` / `Send Error` button**: send selected shell text — or the last 35 lines of shell output — straight to the tab's agent with one click (automatically highlighting in coral as `Send Error` when a command fails).
- **Keyboard Shortcuts (`Cmd+J` / `Ctrl+Shift+\``)**: toggle the focused tab's shared shell drawer open/closed instantly from anywhere.
- **Live OSC-7 `cwd`, Active Process & Error Indicator**: the top-right `>_ Shell` pill updates live with the running process name (e.g., `vite`, `cargo`, `Shell (2)`), tracks live `cwd`, and flashes red if a command fails while the drawer is collapsed.
- **Secret Redaction & High-Risk Command Guardrail**: automatically scrubs API keys, Bearer tokens, and secret env vars before persisting to `~/.godterm/tab-terminals/`, and blocks destructive agent shell commands (`rm -rf /`, `git push --force`, `git reset --hard`, `DROP TABLE`, etc.) unless explicitly confirmed (`confirm: true`).
- **Smart Prompt Context (`Auto-ctx`)**: when enabled, manually running commands in the tab's shell automatically attaches a compact 1-line note on your next agent prompt so the agent is proactively aware without manual reminders.

## [0.5.3] - 2026-12-04

Platforms: macOS (Apple silicon and Intel, universal), Linux (x86_64 and aarch64) and Windows (x64; built on GitHub Actions). The Windows installer and zip are not code signed, so SmartScreen will warn: click More info, then Run anyway.

### Added
- **Shared Per-Tab Shell Terminal (`>_ Shell` pill + `tab_terminal` MCP tool)**: every tab now has a horizontal **`>_ Shell`** pill in the top-right of the pane header (and mobile/iOS toolbar) that opens a resizable, interactive `xterm.js` login shell inside that tab's project folder. Both you and the tab's coding agent share the exact same live PTY session via the new `tab_terminal` MCP tool (`open`, `run`, `send`, `read`, `history`, `status`, `close`).
- **Local Shared Terminal History**: all user and agent commands and ANSI-cleaned output are persisted locally under `~/.godterm/tab-terminals/t<uid>.{log,jsonl}`, searchable from both the inline **History** drawer (with `You` / `Agent` badges and 1-click re-run) and the agent's `tab_terminal(action: "history")` / `tab_terminal(action: "read")` calls.

## [0.5.2] - 2026-12-04

Platforms: macOS (Apple silicon and Intel, universal), Linux (x86_64 and aarch64) and Windows (x64; built on GitHub Actions). The Windows installer and zip are not code signed, so SmartScreen will warn: click More info, then Run anyway.

### Added
- **Floating Jump-to-Bottom terminal pill & native iOS scroll button**: shows `↓ Bottom` (or accent `↓ New output` when streaming arrives while scrolled up) anchored at the bottom-right of any terminal pane, plus a native iOS toolbar scroll-to-bottom action.
- **Redesigned mobile embedded browser (`Bar` / `Split` / `Full`)**: replaces the 3-row stacked mobile browser chrome with a single 38px compact bar, expandable tools drawer (`⋯`), and 1-tap switching between minimized bottom bar, compact split view, and full-screen browser.
- **Native iOS embed mode (`?embed=ios`)**: hides the duplicated 92px web header inside the iOS companion app and disables `WKWebView` outer scroll bounce.

### Fixed
- **Random terminal scroll jumping while agents are running**: added explicit sticky-bottom follow state (`follow`) so streaming TUI spinners, ANSI redraws, and layout resizes never randomly bump the viewport away from the latest output, and pinned both inner `xterm.js` scrollback and outer pane scroll container to the bottom.
- **Terminal `.jump` CSS collision**: scoped `#chat > .jump` separately from `.pane-body > .jump` so the terminal scroll-to-bottom button renders cleanly instead of being misplaced.

## [0.5.1] - 2026-12-04

Platforms: macOS (Apple silicon and Intel, universal), Linux (x86_64 and aarch64) and Windows (x64; built on GitHub Actions). The Windows installer and zip are not code signed, so SmartScreen will warn: click More info, then Run anyway.

### Added
- **Sidebar dock harness & model caption strip**: toggling, hovering, or focusing any provider ring in the bottom-left dock now displays the active harness/model name and tab count (e.g. `Qwen4 · Claude · 1 tab`, `Antigravity · 12 tabs`, `All providers · 15 tabs`) with a matching accent indicator dot.

### Changed
- **Updated README & project visuals**: replaced legacy CLI screenshots with a high-DPI GodTerm Web UI showcase and a supported harnesses logo banner covering Claude Code, OpenAI Codex, Google Antigravity, Grok Build, Cursor CLI, OpenCode, and Local Qwen4.

## [0.5.0] - 2026-12-04

Platforms: macOS (Apple silicon and Intel, universal), Linux (x86_64 and aarch64) and Windows (x64; built on GitHub Actions). The Windows installer and zip are not code signed, so SmartScreen will warn: click More info, then Run anyway.

### Added
- **Local Qwen4 (`Qwen4-35B-A3B`) first-class support**: run Qwen4 locally through your choice of **Claude Code** (default, via oMLX Anthropic `/v1/messages`), **OpenCode**, or **Qwen Code (`@qwen-code/qwen-code`)**. Includes a Qwen4 ring icon in the bottom-left provider dock with a compact corner harness badge, live requirement detection (OS/RAM/GPU, CLI harnesses, oMLX runtime, model weights, server health), 1-click macOS Apple Silicon install & configure wizard, and Linux/Windows `vLLM`/`llama-server` setup scripts.
- **Native SwiftUI iOS companion app (`ios/GodTerm`)**: zero-lag native local composer bar, native Voice Mode (`SFSpeechRecognizer` + `AVAudioEngine` + optional spoken replies), provider logo Harness Filter Ring Bar, live structured Chat transcripts & authenticated Web Terminal, Smart Batch Approvals Inbox, New Tab sheet, Git Status & Changes sheet, photo/screenshot attachments, QR pairing, and Interactive Demo mode.
- **Zero-lag mobile web composer**: sticky local `<textarea>` composer bar on touch devices with per-tab draft persistence, image attach, atomic bracketed-paste send, and 20ms raw keystroke coalescing.
- **Git Worktree-Per-Tab isolated workspaces**: launch parallel agent tabs in isolated git worktrees right from New Tab, with automatic worktree cleanup on archive.
- **Smart Batch Approval Inbox (`Cmd+Shift+A`) & Per-Project Approval Policies**: risk-classified pending approvals (`Safe` / `Review`), 1-click Approve All Safe, and project-scoped safe auto-approval rules.
- **Inline Diff & Review Drawer (`Cmd+Shift+D`)**: inspect live git status, staged/modified/untracked diffs, and recent commits beside your terminal.
- **Auto-Detected Localhost Preview Pill**: pane headers detect dev-server URLs (`localhost:*`) and open them in the embedded browser with one click.
- **Cross-Tab Messaging & Handoffs**: `list_sibling_tabs`, `send_tab_message`, and `read_sibling_tab` MCP tools let running agent tabs coordinate and hand off work directly.
- **Predictive Quota Routing & Project-Centric Workspaces**: burn-rate ETA and headroom scoring for smarter failover, plus sidebar grouping by Project with branch, browser badge, and quick `+` tab launch.
- **1-Click MCP & Skill Sync (`godterm sync-mcps`)**: sync MCP server configurations and skills across CLI harnesses in one step.
- **Native macOS Keyboard Shortcuts**: `Cmd+1..9` tab jump, `Cmd+Shift+P` privacy/demo mode toggle, `Cmd+Shift+A` approvals inbox, and `Cmd+Shift+D` diff drawer.

### Changed
- **50-tab scale performance**: binary-safe `requestAnimationFrame` terminal output batching, bounded 512 KB background buffer, windowed Chat View with turn Markdown cache, and `content-visibility: auto`.
- **Split-view sidebar focus indicator**: in 2-pane and 4-pane split layouts, the currently focused tab now highlights distinctly with accent styling and split-pane slot badges (`1`–`4`).

### Fixed
- **macOS Full Disk Access signing**: `godterm install` now signs both `GodTerm.app` (`dev.godterm.launcher`) and the `godterm` CLI (`dev.godterm.cli`) with your Developer ID identity and writes `shell.sha` before sealing so TCC permissions persist across rebuilds.
- **Phone QR pairing & Tailscale URL sync**: fixed global SVG stroke inflating pairing QR modules into a solid block, and refreshed cached `remote_url` from the Mac's live Tailscale `Self.DNSName` so QR codes always use the active hostname.

## [0.4.2] - 2026-12-02

Platforms: macOS (Apple silicon and Intel, universal), Linux (x86_64 and aarch64) and Windows (x64; built on GitHub Actions). The Windows installer and zip are not code signed, so SmartScreen will warn: click More info, then Run anyway.

### Added
- **Native macOS `WKWebView` desktop app (`GodTerm.app`)**: launches as a standalone macOS app with zero Chrome extensions or browser chrome, integrated traffic lights in the 44px header, native menus (`Cmd+C/V/R/Shift+R/0/=/-`), file picker, mic permissions, external browser handoff, and `godterm://` deep-link support — while keeping the local/remote web app live on `127.0.0.1:7878`.
- **Cursor CLI (`cursor-agent`) first-class support**: isolated account sign-in, session indexing from `.cursor/chats` and `.cursor/projects`, SQLite transcript reading, cross-provider handoff, and live session tracking.
- **All 6 CLI providers for Assistant**: Assistant now supports Claude, Grok (using your signed-in Grok accounts first), Antigravity (`agy`), Cursor (`cursor-agent`), Codex (`codex`), and OpenCode (`opencode`), with an interactive Provider · Account · Model picker right in the Assistant header and in Settings → Assistant.
- **Redesigned Settings & Live Theme Studio**: categorized sidebar navigation with instant search and 10 curated dark & light color palettes with live preview.
- **Provider-first Accounts & New Tab modals**: visual provider cards with logos, `Providers` / `All quotas` toggle in Accounts & Usage, and a redesigned New Tab modal with inline provider management CTAs and recent folder pills.
- **BrowserSkill Chrome profile access flow**: clean `Allow Chrome profile access` card with native `GodTerm.app` permission prompt trigger (`Allow access`, `Privacy Settings`, `Check again`).

### Changed
- Collapsed the desktop top bar into a single 44px row and removed the redundant `Manage` modal (moving Proxy Routes, Memory Saver, and Closed/Archived tabs into Settings and Sessions).
- Toned down UI dividing lines and added Cursor-style hover-only compact scrollbars across the interface.
- Glowline pills and `Open tab` actions now bring `GodTerm.app` directly to the front and jump to the tab via `godterm://` instead of opening a web browser tab.

### Fixed
- Assistant no longer fails with `Account X is not logged in` when a pinned account signs out; it automatically falls back to a signed-in account with the most remaining quota (or another signed-in provider).

## [0.4.1] - 2026-11-30

Platforms: macOS (Apple silicon and Intel, universal), Linux (x86_64 and aarch64) and Windows (x64; built on GitHub Actions). The Windows installer and zip are not code signed, so SmartScreen will warn: click More info, then Run anyway.

### Added
- Glowline (macOS): with Settings > General > "Show agent status on
  Glowline" on and the separate Glowline app running, GodTerm shows a
  pill for every working tab and lights the screen edge when a tab needs
  you, fails or finishes. A tab that needs approval or has a job waiting
  for your answer says so until it is handled, a finished tab shows for
  a few seconds, and a failed one for a minute. At most six pills are
  shown, with a count of the rest. Only tab names and states are sent,
  over a local socket on this Mac; prompts, folders and replies never
  are. Off by default, not synced between machines, and GodTerm does
  nothing when the Glowline app is not running (`[glowline] enabled =
  true` in `config.toml`).
- Cross-provider conversation move and duplicate: Move to and Duplicate to
  now let you pick any CLI provider first and then an account under it
  (for example Claude to Antigravity, Grok, Codex, Cursor or OpenCode).
  Moving within the same provider resumes natively (Claude, Grok and
  Antigravity); moving across providers saves a private Markdown handoff
  transcript under `~/.godterm/handoffs/` and queues a continuation prompt
  automatically once the new tab is ready. Automatic low-quota failover
  still stays within the same provider.

### Changed
- Antigravity CLI (`agy`) permissions: Antigravity accounts now inherit
  GodTerm's global `permission_mode = "bypass"` default (passing
  `--dangerously-skip-permissions`) unless overridden per account, and
  `permission_mode = "auto"` now passes `--mode auto` to `agy`.

### Fixed
- Web app empty tabs: untouched internal fallback tabs (`not started`) are
  now marked as placeholders and hidden from the sidebar instead of
  reappearing when you close the last tab of an account. Dead empty tabs
  with no session can be removed with one click from the sidebar or tab
  menu without confirmation or "nothing to resume" errors.
- Windows: no crash or held prompts on a machine that booted less than an
  hour ago, and portable unit tests and CI checks across Unix and Windows.

## [0.4.0] - 2026-11-27

Platforms: macOS (Apple silicon and Intel, universal), Linux (x86_64 and aarch64) and Windows (x64; built on GitHub Actions). The Windows installer and zip are not code signed, so SmartScreen will warn: click More info, then Run anyway.

The first release since 0.3.0: 0.3.1 was tagged but never published, so its changes ship here too (see "From 0.3.1" at the end). The web app gets a voice bar under the panes, an Apps page, passkey sign in for the remote address, an embedded browser, tab avatars and a way to find and reopen lost conversations. Direct voice is now a plain conversation with one tab, a tab can be sent through a proxy, and Antigravity CLI accounts each get their own Google login. Several of these are new and lightly tested; the notes say which.

### Voice
- Web app: a voice bar below the panes replaces the floating Talk
  button. It has Talk, a Talk to dropdown for the assistant or any tab,
  the mic mode switch, mic mute, the Spoken replies switch and the
  volume. A muted purple mark on the bar, the header mic and the pane
  shows where your voice goes.
- Direct mode is a plain conversation with the tab. Its reply is said as
  it is, in its own words, with no assistant turn in between (so no
  paraphrase and no tokens spent on one). Speech skips markdown, emoji,
  code, tables and links; numbered options are said in order with their
  numbers ("One: ...", "Two: ..."), and questions and options are never
  cut. Talking over it stops it. It no longer says "Queued", "Sent to"
  or "started on it"; a message that waits for a busy tab is marked
  quietly on its line in the panel.
- Direct mode steers a working tab: what you say while a Claude Code tab
  is working is typed in after about a second without new speech (never
  later than about four seconds), so it is taken in at the tab's next
  step. Several things said in a row go in as one message, in order.
  Nothing is typed while the tab shows an approval, a question, a trust
  or login prompt or any other menu; the messages wait and go in as one
  once the prompt is answered. Tabs of CLIs that take no input mid turn
  (Grok and the others) get the merged message when their turn ends.
  Muting the mic or turning voice off drops everything not typed in yet.
- Direct mode can follow the active tab: with `voice.direct_follow` on
  (off by default), switching to another running tab, in the app or in
  the web app, moves your voice there after a moment and GodTerm says
  "Now talking to" and the tab's name. With it off, the web app offers
  a small "Move here" bar instead.
- Reply length: Brief, Normal or Detailed (`voice.talk_level`) sets how
  much is said out loud; what is written stays the same. In direct mode
  Brief says the first sentence, Normal the opening and Detailed all of
  it, and questions and options are said at every level. The control is
  on the voice bar, in the voice menu and in Settings > Voice (web and
  terminal).
- One Spoken replies switch in the web voice menu replaces the speaker
  button, the "On 80%" label and the separate Speak typed replies
  switch. It is the same switch as Talk back in Settings > Voice, and
  turning it on takes effect at once.
- Volume and mute act on the reply that is playing, on the Mac and in
  the browser, instead of only on the next one.
- Web app: an Input row in the voice menu picks which of the browser's
  microphones is used. The choice is kept per browser, a change while
  the mic is live switches at once, and an unplugged microphone falls
  back to the system default until it returns.
- Web app: the voice menu is about half as tall. The four mic modes are
  one segmented control with the mute switch in its header, and voice
  pickers have a Preview button that plays a short sample.
- Talk with this tab (tab menu in the web app): an assistant
  conversation bound to one tab. It sees only that tab, answers for it
  while it works and acts on it; closing it brings the main thread
  back. Assistant replies about one tab carry a small tab pill in the
  main thread.
- The whisper server (about 2 GB of memory) is stopped after five
  minutes with the mic muted or push to talk unused
  (`voice.stt_unload_after_s`, 0 = never) and starts again on the next
  use without losing the first words. The voice line shows loading and
  unloaded, and a server orphaned by a crash is cleaned up at the next
  start.

### Web app
- Apps (new): a personal catalog of what you built on this machine.
  It lists every app, game, utility, dashboard, page, tool or library
  from a catalog file (`apps.json` in the data folder, written by an
  agent) merged with the folders known from session history, with
  search, kind chips and sorting. Each card reopens its conversations
  or starts a new chat in its folder; Describe and Refresh catalog open
  a tab with a ready prompt that you send yourself.
- Apps keeps projects whose folder is gone: they are marked Missing,
  their conversations can be reopened after you confirm that the empty
  folder is made again, and Rebuild from history asks the agent to
  restore the project from a git remote or from the conversation.
- A tab's job request (create, update or delete a job, adopt a loop)
  now shows in the web app: a banner with Yes and No on the tab's pane,
  "needs your OK" on its list row, and a place in the approvals count.
  Before, only the terminal UI showed it, so in a browser it expired
  unanswered. A request waits an hour instead of ten minutes, and a
  phone gets a push for it.
- Passkey sign in for the remote address (new): Settings > Remote
  access sets up the Tailscale HTTPS address and can require a passkey
  (Face ID, Touch ID, a security key) for every remote request, with a
  list of signed in browsers, a one time recovery code and
  `godterm login reset`. The address is private to your tailnet unless
  you turn on Funnel, which needs login on first. The browser on the
  machine itself keeps the token link. Only you, from the app, can
  change these settings; tabs and the assistant cannot.
- Embedded browser (experimental, off by default:
  `web.embedded_browser`): a headless Chrome page beside the terminal
  for local dev servers and public pages. You see and click it live and
  the tab's agent drives the same page with an `embedded_browser` tool.
  One Chrome is shared by all tabs, each tab owns its pages (up to 6),
  idle pages sleep, and a page can be opened in Chrome or Safari. The
  view is in the web app only, and it has not been run on a real phone
  yet (docs/EMBEDDED_BROWSER.md).
- Tab avatars: a round picture per tab with a harness badge and a
  status dot, set from the avatar menu, by drag and drop or by the
  tab's agent (`set_tab_avatar`); `web.tab_avatars` and a per device
  toggle turn them off. A tab's accent color tints its row, pane
  outline, header and the status bar.
- New tab sheet: Existing sessions finds conversations that are not
  open in GodTerm and opens them. A session running in a terminal can
  be taken over, and one that is open in Claude Desktop says so.
- Relink a lost conversation: a tab whose conversation file moved or
  whose folder changed says so and offers the matching conversations to
  link it to again.
- Tab menu: Reload tab (stop and resume in place), Open in GodTerm
  desktop and, for Claude tabs, Open in Claude Desktop.
- Tab list: an archive button per row with a 5 second countdown that
  can be cancelled, and a Restore toast.
- Account emails show in every account list (Move to, Duplicate to,
  Copy session to, Usage, Accounts) with one Show emails toggle per
  device; when hidden they are not rendered anywhere.
- The pane header shows whether an account shares data for model
  training (Claude, Grok, Cursor), read only, with a link to the page
  where you change it.
- The sessions sheet filters by Antigravity and OpenCode too, the Git
  panel refreshes itself every 15 seconds, the assistant message box
  has a clear button, and icons are one consistent set with a distinct
  icon per action.

### Tabs and sessions
- A route per tab (new): a tab's agent can be sent through a proxy of
  your own (`http://`, `https://`, `socks5://`, `socks5h://`), chosen
  with the Route chip in the web app's top bar or Manage > Routes. A
  routed tab is not started while its route is down unless you say so.
  It sets the proxy variables for the tab's process and is not a kill
  switch: programs that ignore them connect directly. Only the user
  sets routes; agents cannot, and routes are never synced.
- Routes through a Tailscale exit node (experimental): a route can use
  a userspace `tailscaled` that GodTerm runs for it, leaving the system
  Tailscale alone. This kind has been tested against stand-ins only,
  not end to end against a real tailnet, so treat it as a preview.
- Tabs of one account in the same folder no longer drift onto each
  other's conversations. A new Claude tab is started with its own
  session id (`--session-id`), a tab that has a session keeps it
  however new a neighbouring transcript is, and a change inside a
  running tab (`/clear`, a fork) is followed only through the harness's
  own record for that process. Every session change of a tab is logged
  with the old id, the new id and the reason.
- Claude Code tabs run with telemetry, error reporting and the feedback
  survey off, and every harness is started with `DO_NOT_TRACK=1`.
- The data folder can live anywhere: `godterm data-path <folder>`
  copies (or `--move`s) it and writes a pointer file (`location` in
  ~/.godterm); GODTERM_HOME still wins. Settings > About shows the
  current path.
- A moved tab keeps its pin, color and group.

### Coding agents
- Antigravity CLI (`agy`) accounts (preview): each account runs in its
  own home with its own Google login (macOS and Linux), so several
  Google accounts can be signed in side by side. State (working, ready,
  needs approval), the conversation id, sessions, the tab job tools and
  the usage the CLI reports are read from the CLI itself. Its screens,
  files and flags were checked against the real CLI, but Google sign
  in, the account's email, plan and quota, and a real approval prompt
  have not been exercised end to end with a signed in account yet
  (docs/CLI_HARNESSES.md lists what is unverified).
- Antigravity conversations made with plain `agy` in a terminal show
  up in GodTerm as "Antigravity (plain terminal)", in the web app's
  Sessions page and in New tab > Existing sessions. Opening one asks
  first, then copies that one conversation into an Antigravity account
  and resumes it there; the original is left as it is and no login is
  copied.
- Web app: the Sessions page's Agent filter lists every agent that has
  an account or sessions instead of only Claude and Grok, and an empty
  result names the filters that are on.

### Fixed
- Loops: a tab is asked to stop a job at most twice, never twice at
  once, and a job that is no longer listed counts as stopped.
- A durable job (`.claude/scheduled_tasks.json`) shared by several tabs
  of one folder is listed once, under the tab that created it, so
  stopping it asks one tab and counts it once.
- Web settings: the microphone and speaker lists are loaded when the
  settings are listed, so the pickers are dropdowns and not text boxes.
- The speaker switch shows off when talk back is off, and turning it on
  turns talk back on.
- Web mic: a remembered recorder no longer pins capture, raw audio is
  tried first, and the recorder asks for 128 kbps.
- Direct mode reads a tab's reply even while the tab has a background
  shell running.
- Voice off or mute drops spoken messages that still wait for their
  tab, and tab events are not spoken from a stale voice turn when the
  mic is off.
- The tab list no longer flips order: a tab's recent activity time
  never moves backwards.
- Deliveries to a tab wait 10 seconds after your last keystroke there,
  only typed text counts as a draft (a dim suggestion in the input box
  does not), a new tab is not held back as if you had just typed in it,
  GodTerm's own typing into a tab does not hold the next delivery, and
  a delivery that fails because the tab never became ready says what
  the tab was doing.
- A job that fails the same way again is not announced again.
- Taking over a session that is not running anywhere simply opens it.
- A folder written with a trailing slash maps to the same project
  folder as the plain one.

### From 0.3.1 (tagged 2026-10-27, never published)
- Web app: Loops and Scheduled in the toolbar with live counts, and a
  job can be edited from the web app. The tab list sorts by Recent
  activity or Least recent, shows "active 5 min ago" on each row, a
  small harness mark before each name and compact dots for working
  tabs, loops and jobs.
- Assistant (web and terminal): the model is chosen from a dropdown and
  defaults to Sonnet 5.5 at low effort. Every message carries the tab
  in view as a small tag, the sentence being read aloud is highlighted,
  and the web panel is resizable with a context selector (all tabs or
  this tab) and timestamps.
- Model lists come from the harness itself (Anthropic `/v1/models`,
  Grok models and so on) instead of a fixed list.
- Dropping files onto a terminal pane uploads them and types their
  paths. Reopen on a tab that is in the list but not running starts it
  again in place.
- Settings sections have group headers and a search.
- GodTerm Sync tools: `sync_plan`, `sync_init`, `sync_clone`,
  `sync_pause` and a richer `sync_status`; Codex and Cursor sessions
  are in the session index.
- Focus, mouse and cursor reports from a viewer no longer count as tab
  activity, deliveries wait while you have text in a tab's input box,
  and a tab stopped at its usage limit is not busy.
- Fixed: a tab whose conversation file has no messages starts a new
  conversation instead of failing to resume; a web pane follows a
  moved tab to its new id; confirm sheet buttons wrap instead of
  clipping.
- Windows: the port is finished. The assistant's system prompt is
  passed by file, sync and git paths use portable separators, image
  paste handles drive paths, and the unit tests that were skipped on
  Windows run on every push.

## [0.3.1] - 2026-10-27

Tagged, but never published as a release: the downloads went from 0.3.0 straight to 0.4.0, whose notes include these changes.

Platforms: macOS (Apple silicon and Intel, universal), Linux (x86_64 and aarch64) and Windows (x64; built on GitHub Actions). The Windows installer and zip are not code signed, so SmartScreen will warn: click More info, then Run anyway.

A polish release on 0.3.0: a calmer, clearer web app, an assistant that defaults to Sonnet and knows which tab you are looking at, model lists that come from the harness itself, and the Windows port finished.

### Added
- Web app: Loops and Scheduled in the toolbar, each with a live count; a
  job can be edited from the web app.
- Web app tab list and panes: a small harness mark before each tab's
  name, green working dots, compact dots for background loops and jobs,
  muted colored pills in the pane header and bottom bar, and the
  account email as a pill (a tap hides or shows it; shown only where
  GodTerm's privacy settings allow). The tab state now says which
  harness each tab runs.
- Web tab list: sort by Recent activity or Least recent, with "active 5
  min ago" on each row, and a pending move is shown in the list and the
  status bar, with Move now in the move picker.
- Assistant (web and terminal): the model can be chosen from a dropdown
  and defaults to Sonnet 5.5 at low effort. Every message carries the
  tab in view as a small tag (not in the words), and "All tabs" sends
  the words as they are. Tapping the current tab context lists the
  recent tabs. The sentence being read aloud is highlighted, a gear
  opens the assistant's settings, and a TTS toggle sits beside the mic.
- Web assistant: a resizable panel, a context selector (all tabs or
  this tab), message timestamps, soft colored bubbles, a Talk button
  with a drag handle that moves into the panel when it covers the
  terminals.
- Assistant: `work_status`, one cheap call behind every status
  question, and log entries that carry when they were written.
- Model lists: the model bar and the assistant dropdown show the models
  the harness really offers (Anthropic `/v1/models`, Grok models and so
  on) instead of a fixed list.
- Dropping files onto a terminal pane uploads them and types their
  paths; file drags no longer navigate the page away.
- Reopen on a tab that is in the list but not running starts it again
  in place, resuming its conversation.
- Settings: sections have group headers (the first open, the rest
  closed; a search opens the matches), and the voice engines are named
  Voice engine and the assistant's own.
- GodTerm Sync tools: `sync_plan`, `sync_init`, `sync_clone`,
  `sync_pause` and a richer `sync_status`; Codex and Cursor sessions are
  in the session index.
- `scripts/e2e/gate.sh`: a fast web gate that checks every screen at
  five sizes, combinations and flows against the dev mock.

### Changed
- Focus, mouse and cursor reports from a viewer no longer count as tab
  activity, and a prompt gets 25 seconds to start before a delivery
  fails.
- Deliveries to a tab wait while you have text in its input box.
- A tab stopped at its usage limit is not busy, and stale subagents no
  longer hold a move.

### Fixed
- A tab whose conversation file has no messages starts a new
  conversation instead of failing to resume it.
- Web app: a pane that showed a moved tab follows it to its new id; a
  kept terminal shown again is sized correctly; no NaN scroll positions
  or WebGL errors after rapid tab switches; confirm sheet buttons wrap
  instead of clipping; the assistant header fits narrow panels.
- Windows: the assistant's 50 KB system prompt is passed by file instead
  of the command line, web sign-in finds who holds the other end of a
  connection, sync and git paths use portable separators and local
  remotes, image paste handles drive paths and `file:///C:/` URLs, and a
  tab's exit is reported when ConPTY keeps its output open.
- The wheel tests no longer depend on mouse reports counting as typing.

### Windows port and CI
- The unit tests that were skipped on Windows (sync, git, assistant,
  events, images, background locks) are ported and run on every push;
  a dispatchable workflow runs chosen tests on a Windows runner.

## [0.3.0] - 2026-10-26

Platforms: macOS (Apple silicon and Intel, universal), Linux (x86_64 and aarch64) and Windows (x64; built on GitHub Actions). The Windows installer and zip are not code signed, so SmartScreen will warn: click More info, then Run anyway.

This release adds GodTerm Web, the whole app in a browser on a desktop, a tablet or a phone, plus a Git section per tab, GodTerm Sync between machines, an Accounts screen and a live view of a tab's browser. GodTerm Web, Git and Sync are new, so feedback is welcome.

### Added
- GodTerm Web: the whole interface in a browser, served by the running
  GodTerm (off unless `[web] enabled = true` or `godterm --web`; it binds
  127.0.0.1:7878, and over Tailscale with `tailscale serve` or the
  tailnet listener). Every tab is a live terminal (xterm.js) that shows
  the same tabs, PTYs and assistant as the terminal UI at the same
  moment, with the assistant chat, approvals, toasts, jobs, loops, modes,
  usage, sessions search, tab options and new tabs. A reconnect resumes
  each tab with only the output it missed.
  - Phones: installable as an app (PWA, share target), a key bar with
    Esc, Tab, Ctrl, arrows and Enter, swipes between tabs, pasted and
    picked images, a composer that keeps its draft, and a tab that fits
    the screen so zooming rewraps the text.
  - Desktops: split panes, a resizable tab list with status chips and
    groups, a docked tab panel, a status bar with the tab's repo and
    voice, a tab that fits its pane while in use, and the tab's accent
    color in the list, pane header, title and status bar.
  - Voice from the browser: push to talk and open mic with a level
    strip, wake word, direct mode and brainstorm, a voice per browser
    (Kokoro af_heart by default), mic mute, and the agent's volume and
    speaker mute in that browser.
  - Push notifications when a tab waits for approval, finishes or fails,
    or the assistant asks for a yes (only the tab name and the kind are
    sent).
  - One Settings screen with a search through every row, one theme
    (Dark by default), a debug log (`godterm web-log`), and an Update
    button when a newer web build is served.
  - Layouts from a phone to a large display: the desktop layout from
    760 px (an iPad upright), a squeeze that keeps the terminal 520 px
    wide and narrows the panel and the chat before folding the tab
    list, a status bar and pane header that drop items by priority,
    splits that respect a minimum pane, centred dialogs on a desktop,
    and larger chrome and wider defaults from 1800 px.
  - The assistant panel reworked: times on older messages and day
    dividers, Retry on a failed question, an Open button for the tab a
    reply names, one wording for the mic on every control, and no "Not
    connected" flash while the page first connects.
  - Keyboard access: F6 and Shift+F6 move between the areas (nothing
    reaches the terminal), Shift+Esc goes to the pane header, one focus
    ring on every control, the focus kept inside a sheet and given back
    on close, a ? sheet with the shortcuts, a title on every icon-only
    button, and AA contrast for the secondary text in both themes.
  - An Open on Mac button brings the GodTerm app to the front. A pane
    sized by another device says so and takes the size back only on
    typing or the hint.
  - Settings > Sync is a screen with Preview, Enable, Join, Sync now,
    Pause and leases. The Git screen asks the tab's agent (Commit and
    sync, Commit only, Sync with remote, Review changes, Clean up
    untracked, or a question) with the repo facts and the safety rules;
    the direct git buttons sit in a collapsed Manual git actions
    section.
  - The Browser section chooses, adds, makes primary, removes, clears
    and opens a tab's Chrome profiles (several per tab) and links a
    connected browser to its profile. The pane header shows the tab's
    folder (a click copies it), account, model, branch and state.
- Voice status answers: "what's going on", "give me an update" and "how
  about X" start with `work_status`, one cheap local call that reads
  every tab's transcript, its subagents' transcripts and its screen, and
  returns the tabs grouped needs you, working, finished and idle, each
  with what it is doing, what it needs from you, its background work
  and its jobs and loops. "What else" continues the list. A tab whose
  Agent tool subagents still run counts as working, never idle, in the
  tab list, the web app and the assistant's answers alike, and a tab's
  answer held for a quiet moment is told after 90 seconds at the latest.
- Sync from the app and the assistant: `sync_plan`, `sync_init`,
  `sync_clone`, `sync_pause` and a richer `sync_status`, a pause switch,
  checks before init or clone, and a clone that refuses a repo that is
  not private.
- Assistant log entries carry when they were written, and
  `scripts/e2e/web_perf.mjs` measures the web app (load, keys, stream,
  flood, resize, reconnect, soak) against the budgets in docs/WEB_APP.md.
- Git section per tab (tab options > Git..., the ⚠ next to a tab's name,
  or the web tab menu > Git): branch, remote, the GitHub owner, repo and
  gh account it belongs to, warnings ("Not backed up: no GitHub repo",
  unpushed commits, uncommitted changes), and commit, push, pull (fast
  forward only), fetch, branches and a new private GitHub repo. Each one
  shows its plan first and runs only on your confirm; GodTerm never
  commits, pushes or forces on its own. Settings > GitHub sets owners,
  ordered folder rules and bindings with a live preview and a diff to
  confirm, and the web Git screen picks a gh account per owner and can
  log in a new one. The assistant gets read only git tools (`git_status`
  and more) and `godterm projects --git` lists each repo's state.
- GodTerm Sync (`godterm sync init | clone | status | now | plan |
  doctor`, Settings > Sync): GodTerm's own state, accounts layout and
  conversations kept in private GitHub repos you own, so a second
  machine can pick them up. Files are collected from an allowlist,
  conversations go as append-only monthly repos, and secrets and large
  files are checked before anything is pushed. Leases keep one machine
  in charge of a conversation at a time: a tab another machine holds
  opens read only, with Take over and Release in the app, the web app
  and the assistant (each asks first).
- Accounts screen in the web app: log in an account with a pasted code,
  add, rename, color and remove accounts, and long-lived tokens, with a
  confirm for each destructive action. Tokens live in the keychain, an
  output filter catches a token before any screen, frame or log sees
  it, and a token syncs only when you turn it on for that token and
  only into a state repo GitHub reports as private.
- Live browser view: the web Browser section shows the page the tab's
  agent has open in its own browser (BrowserSkill), about 1.5 pictures a
  second while someone watches, and takes clicks, wheel, typing, keys,
  back, forward, reload and navigation. GodTerm attaches to the agent's
  session and never starts one by itself.
- Find in every tab: Ctrl-a * (or find in the palette) searches every
  tab's screen and recent history on every account as you type; Enter
  or a click goes to the match.
- The command palette jumps to any open tab by name, account or folder.
- Claude tabs offer Fable in the model bar, and the web Switch model
  offers each tab's own models.
- Codex and Cursor sessions in the sessions search and the web tab
  filter's Other sessions, next to Claude and Grok.
- First run as one flow: welcome, voice or not, an agent picker that
  marks which CLIs are installed (and installs Claude Code or Grok Build
  after a confirm), the agent's own login steps, then the tour.

### Changed
- Tabs and subagents no longer talk to the user on their own:
  completions go to the assistant, which decides what to say.
- Tabs with background work count as busy, not idle, and a tab at its
  prompt reads ready everywhere.
- More readable dim and faint text, and tight pane headers say ready or
  approval instead of a bare waiting.
- Empty states and errors say what to do next; a shorter tour; Help and
  the README key lists match the real bindings, and Help scrolls on
  short terminals.

- GodTerm Web's first screen is under 100 KB gzip: only the first
  screen's modules load before the first paint (keys, push, images, the
  debug log's hooks and voice come after it or on first use), a pane's
  terminal is made when the pane is first shown, the socket opens
  before the modules set up, and the server keeps HTTP connections
  alive and gzips big snapshots for browsers that ask.
- GodTerm Web on phones and tablets: every control a finger lands on is
  44 px, the key bar is ordered by use and keeps one safe area inset, a
  finger drags a bottom sheet down to close it, a key puts the on-screen
  keyboard away, a phone on its side drops the header while the
  keyboard is up, an iPad with a hardware keyboard hides the key bar,
  Retry rows where a load can fail, sticky sheet titles, skeleton rows
  while lists load, empty states with a hint and an action, raw values
  in words, Add to Home Screen on iOS Safari, and an install tip that is
  rarer and dismissible.
- Web voice: barge-in from a browser's mic as from the Mac's (stop at
  once, duck); when GodTerm's own mic mute refuses the mic, the strip
  offers Unmute; a reply's clips fade at their edges and stay under full
  scale.
- A request spoken into the web app is that browser's (open and layout
  words change its view), as a typed one is.

### Fixed
- Cross harness: Grok Build 1.0.69 tabs read as ready and working, so
  prompts sent to them are no longer reported dropped; Cursor's approval
  keeps all its options, and numbered options that wrap, Antigravity's
  folder trust and an OpenCode draft are read in a narrow tab; the web
  app offers only the answers a CLI prompt can take; the assistant panel
  on Grok no longer shows a false "log in an account" note.
- Stability: a vt100 panic no longer kills a tab's reader (the screen is
  rebuilt), no UI freeze on huge CSI counts, no dead app after an input
  thread panic, and a resize that cuts a wide character in the last
  column lays the screen out again.
- Damaged state files are moved aside and the start is clean.
- Reopened and restored tabs keep their Browser binding; narrow panes
  keep a compact Browser button; sign in and Remote Control links open in
  the default Chrome profile.
- The Homebrew cask installs on every supported macOS (it refused all
  but one).

- GodTerm Web: an opened tab starts at its end (no jump to the top, no
  NaN position or WebGL errors), a lost WebGL context is retried, the
  phone keyboard layout never reuses a height from another orientation,
  messages stay under open sheets and above the chat's attachments, a
  swipe that starts on a tab row no longer opens its options, every
  dialog's buttons are back, toasts sit under an open dialog's scrim and
  above the Talk button while push to talk is on, the status bar keeps
  the keyboard focus across a repaint, popovers stay out of the safe
  areas, and a logged out account's Usage row says so.
- A slash command counts as done when the screen shows its answer or
  the tab's model or effort changed; it is dropped only while it still
  sits in the input box.
- The Sync screen says that a restart is needed when GodTerm has no
  sync plan yet, and a join check no longer warns "there already".

### Security
- The update signature names the version, so an old signed build cannot
  be offered under a newer tag; the updater refuses a signature without
  it.
- The assistant's read-write control token is accepted only from the
  assistant's own process tree, a turn that reads out a tab's answer
  cannot change anything, and a restart to update needs your clear yes.
- Private, atomic writes for config rewrites, the usage cache and logs;
  whisper-server is adopted only when it is GodTerm's own child; a
  private socket folder.
- Dependencies: rustls 0.23.46, rustls-webpki 0.103.16 and webpki roots
  1.0.11 (RUSTSEC-2026-0346 to 0349 and 0381 to 0383); `cargo audit` is
  clean.
- SECURITY.md describes the threat model, what is trusted and the known
  limits, and what Sync reads, refuses and never touches.

## [0.2.13] - 2026-10-22

Platforms: macOS (Apple silicon and Intel, universal), Linux (x86_64 and aarch64) and Windows (x64; built on GitHub Actions). The Windows installer and zip are not code signed, so SmartScreen will warn: click More info, then Run anyway.

This release adds a spoken first-run onboarding, update mode, a Kokoro voice picker and optional local voices. The onboarding and the local voices are new, so feedback is welcome.

### Added
- Update mode: "update mode", "keep me posted" or "give me updates"
  (also Voice ▾, the command palette and Settings > Voice) and GodTerm
  tells you, a sentence or two per project, what changed in every active
  tab as things move: finished work, approvals, errors, to do steps done,
  subagents and background commands, jobs that ran. Claude tabs are read
  from the new part of their transcript, the other CLIs from their screen
  state. Big news comes at once (at most every `[voice] updates_gap_s`,
  60 s), progress in a roundup every `updates_every_min` (4) minutes and
  only when something changed; nothing already announced is repeated.
  It never talks over you and waits while paused, brainstorming or in
  direct mode; with voice off or muted the same words show in the
  assistant panel. "What's the latest?" gives a roundup any time. "Stop
  updates" or "quiet" ends it. No model is called: the wording is built
  locally, so it costs nothing.
- Voice onboarding: on a brand new install the first window, before any
  UI, speaks a short hook and offers "Turn voice on" (Enter, or say
  "yes") or "Skip" (Esc), with a gentle reminder after 20 s. With a yes it
  installs what voice still needs (the Settings > Setup installer, after a
  second yes), checks the mic with a live meter and the speaker with the
  local Kokoro voice, then walks through five short steps done by voice
  through the real assistant: ask how something works, log in a Claude
  session, create a project in account 1, log in a Grok session, change
  the layout or open loops. Each step is skippable ("skip", "next",
  Ctrl-a J), "stop onboarding" ends it, and a recap card keeps the most
  useful phrases (Ctrl-a J, "what can I say", the palette). Logins and
  new accounts still need their own yes. It runs once; existing users
  never see it unless they ask: `godterm --onboarding`, the palette,
  Settings > Voice > Replay voice onboarding, or "voice onboarding".
- Optional local voices as alternatives to Kokoro, which stays the default
  (Kokoro af_heart). Apple Silicon Macs only, and nothing is downloaded
  unless you ask for it:
  Chatterbox Turbo (more natural, streams its audio, can clone a voice
  from a short clip, about 5 GB RAM, MIT) and Ming-3.0 (5 English voices
  or a voice designed from a description, about 4 GB RAM, MIT). Each is
  installed only after a yes in
  Settings > Voice and Audio, which shows the download (about 2.9 GB),
  memory, speed and license first, and can be removed again. They run in
  a helper process GodTerm manages (kept warm, unloaded when idle,
  restarted after a crash) over a private pipe; when one fails Kokoro
  speaks and a note says why once.
- Kokoro voice choice: Settings lists the 28 English voices, American
  then British, female then male, with their official grades and a
  Preview; the engine row shows where each engine runs, its memory,
  speed and license. Voice commands: "use the Bella voice", "use the
  local voice", "use chatterbox", "use Kokoro", "use the Grok voice".
- Demo mode with all six harnesses: `godterm --demo --demo-harnesses`
  opens a made up world with one account per agent CLI (Claude Code,
  Grok Build, Codex, Cursor, Antigravity, OpenCode), each tab running its
  own scenario with that CLI's screens and approval prompts. Plain
  `godterm --demo` is unchanged.

### Changed
- Demo mode no longer reads your real Chrome profiles: the Browser button
  and dialog show made up profiles from the demo home.

### Release
- The release script signs SHA256SUMS from a private Python venv when the
  system Python lacks the `cryptography` package.

## [0.2.12] - 2026-10-21

Platforms: macOS (Apple silicon and Intel, universal), Linux (x86_64 and aarch64) and Windows (x64; built on GitHub Actions). The Windows installer and zip are not code signed, so SmartScreen will warn: click More info, then Run anyway.

This release adds Codex, Cursor, Antigravity and OpenCode as tab harnesses (thanks to Waylon Brown, #1) and a per tab Browser button.

### Coding agents: Codex, Cursor, Antigravity and OpenCode
- What is supported: launching and resuming them in a tab, typing into them,
  permission modes, approvals answered with each CLI's own keys, and
  voice-driven tab creation. What is not: usage meters, a model picker,
  transcript browsing and transcript based message receipts (a send is
  reported only as delivered or not), moving, copying and failover to
  another slot (refused), and archiving until a session id is recorded.
  Antigravity has no tab job or browser tools.
- Interactive Codex CLI, Cursor CLI, Antigravity CLI (`agy`) and OpenCode
  slots, with agent selection in Add account and setup, binary overrides,
  native launch/resume flags and supported permission modes, by Waylon
  Brown (#1). Codex uses an isolated `CODEX_HOME`; the other three use
  native shared login stores. Login, usage, transcript browsing and
  MCP/plugin administration stay CLI-managed for these harnesses; see
  docs/CLI_HARNESSES.md.
- Making them fit the rest of GodTerm: voice approvals only press keys read
  off the prompt (never Claude's 1 / 2 / Esc guess); a slot of these CLIs
  does not inherit the global `bypass` default (it would switch off their
  sandbox or approvals), only its own `permission_mode = "bypass"` does;
  session ids that could be read as an option are refused in resume flags.
- Checked against the real CLIs (codex 0.153.4, cursor-agent 2026.10.19,
  agy 1.4.4, opencode 2.0.32) with captured screens as test fixtures:
  - OpenCode 2.x rejects `--agent` ("Unrecognized flag"), so plan mode is
    now a per-launch config file (`OPENCODE_CONFIG`, `default_agent`) read
    by a private `--standalone` server; `bypass` maps to `--auto`; a login
    tab runs `opencode auth login`.
  - Approvals, folder trust and "working / waiting / ready" are read from
    each CLI's own screen: Codex answers `y` / `p` / Esc (and 1-4 on its MCP
    prompt), Cursor `y` / Tab / `n` (never "Run Everything"), Antigravity
    1-4 and arrows for folder trust, with the command or tool named in the
    approvals queue.
  - Tab job and browser tools now reach Codex (`-c mcp_servers.godterm...`
    with the tab's identity from the environment, its tools pre-approved
    because GodTerm asks you itself, and the hint as
    `developer_instructions`), Cursor (a per-tab `--plugin-dir`) and
    OpenCode (a per-tab config file), without touching your own config.
    Antigravity only reads its global `mcp_config.json`, so its tabs keep
    refusing, and say why.
  - Their panes get the bar again, without a model picker: the loops and
    Browser buttons stay and the model is chosen in the CLI. The Browser
    button says what Antigravity cannot do.
  - A tab you quit (not one GodTerm closes) keeps the session id the CLI
    prints on exit, so Enter, a restart or "reopen closed tab" resume it.

### Fixed
- A prompt is never pasted into a question dialog. A screen that waits for
  Enter to select or Esc to cancel (a question from the agent, a menu) counts
  as needing an answer, and a delivery that finds one open fails with a
  reason instead of answering it.
- A scheduled job follows its tab when the tab is moved: the job takes the
  tab's new id and account.

### Release tooling
- Windows artifacts can be built on a GitHub hosted runner
  (`build-windows.yml`, `WINDOWS_FROM_CI=1 scripts/release/all.sh`) when the
  Windows build machine is not available.

### Menu bar
- The Approvals button in the menu bar turns brick red and blinks slowly (once a second) while anything waits for your yes, so it is hard to miss; a waiting tab's `!` marker is red too. `ui.blink_attention` (Settings > General, default on) turns the blinking off and leaves it solid red. It pauses while the terminal window is not in front.

### Browser (BrowserSkill)
- A Browser section in Settings and the tools `list_browsers` and
  `browser_status` show BrowserSkill (`bsk`): version, daemon state,
  `bsk doctor`, connected browsers, which Chrome profiles have the extension
  and which accounts have the skill. The look is passive and rate limited,
  runs on a background thread with a timeout on every call and never starts
  the daemon.
- `install_browser_skill` (and a Settings button) copies the BrowserSkill
  skill into chosen Claude and Grok accounts after one confirmation, keeps a
  newer copy unless forced, and allows `Bash(bsk:*)` in a Claude account's
  settings.json (backed up first, other keys kept). Tab agents get the two
  read only tools and a hint on how to pick a browser. GodTerm does not
  install `bsk` or the extension.
- A Browser button at the right end of each pane's bottom bar (next to the
  loops button), also Ctrl-a i and "browser: Chrome profile for this tab" in
  the palette. It opens a small dialog for that tab: the Chrome profiles
  with name, email and the extension's state (not installed, installed but
  off, on). Choosing a profile binds it to the tab and makes it the default
  profile for links. If the extension is missing the dialog offers (after a
  yes) to open its Chrome Web Store page in that profile, and says that
  Chrome makes you press Add to Chrome yourself; if it is installed but off
  it offers to open chrome://extensions there. GodTerm then looks every few
  seconds, only while the dialog or a pending enable is open, and marks the
  tab ready when the extension is on. The button shows the state: browser,
  browser: Work (add), browser: Work (turn on), and a check mark when ready.
  GodTerm only reads Chrome's profile files and never writes to them.
- The binding is per tab: saved with the tab, kept when the tab is moved or
  copied to another account, and scoped. A tab's own `list_browsers` and
  `browser_status` answer with its bound profile and the connected browser
  that is it (matched by the extension's Browser name, or the only one), and
  nothing about other tabs; the tab's hint says to use only that browser.
  The assistant sees it as `browser` in `get_state`.
- `[browser] default_profile` is the Chrome profile folder where links open
  when asked ("open this link in Chrome", `open_path` with http(s) links).
  The profile last chosen on a tab's Browser button sets it; Settings >
  Browser shows it with a Change button that steps through the profiles. A
  tab with its own profile uses it for links opened for that tab. Command:
  `open -na "Google Chrome" --args --profile-directory=<dir> <url>` on macOS,
  `google-chrome --profile-directory=<dir> <url>` on Linux, `start chrome`
  on Windows.

## [0.2.11] - 2026-10-15

Platforms: macOS (Apple silicon and Intel, universal), Linux (x86_64 and aarch64) and Windows (x64; built on GitHub Actions). The Windows installer and zip are not code signed, so SmartScreen will warn: click More info, then Run anyway.

Version 0.2.10 was never published, so this release also carries everything listed under 0.2.10 below.

### Loops & schedules
- GodTerm now owns scheduled jobs. A cron manager keeps them in
  `~/.godterm/jobs.json` and a scheduler tick fires them: it wakes closed
  and archived tabs, follows a catch-up policy for runs missed while GodTerm
  was off, warns before an end date and leaves a receipt for every run. The
  assistant has `create_job`, `list_jobs`, `update_job`, `delete_job`,
  `run_job_now` and `adopt_loop`.
- A Loops & schedules section above the assistant chat shows a detail card
  per row: the prompt in full, the cron in plain words, who runs it, the next
  and last run, the expiry and the id. Labeled buttons (Manage with GodTerm,
  Run now, Stop, Pause or Resume, Delete, Open tab, Close), rows grouped by
  tab with aligned columns, as many rows as fit with wheel and key
  scrolling ("3 to 9 of 14"), and duplicate loops shown once. The Loops view
  shows the same card.
- Each pane has a loops drawer: the tab's loops with next and last run, Run
  now, Cancel, Copy and New loop (Ctrl-a ;). Grok's scheduled tasks are read
  too, and `show_tab_loops` opens it by voice.
- The agents inside Claude and Grok tabs can manage their own GodTerm jobs.
  Each tab gets a `godterm` MCP server with only `create_job`, `list_jobs`,
  `update_job`, `delete_job` and `adopt_loop`, limited to that tab's jobs and
  loops (it cannot name another tab, and has none of the assistant's tools),
  and a hint to prefer them over CronCreate and /loop. Each new job or change
  asks you first, in a dialog against that tab. Switch: `tabs.jobs_tools`
  (default on), applied to tabs started or resumed from then on.

### Assistant
- The assistant panel is a window: width carets and Ctrl-a { }, edge drag,
  minimize to a strip, maximize and close, a quick action bar and a framed
  three row composer that grows. It starts open, and the mic starts off
  unless it was on at the last quit.
- Replies render markdown: tables as aligned grids (cards when narrow),
  lists, code, bold and line breaks. Speech never reads markup.
- `send_prompt` to a busy tab takes a mode: auto, queue, background or
  side. A question goes through Claude Code's /btw side channel and the
  answer is read back; a work request goes to a background session forked
  from the tab's session; queue stays explicit. The receipt names the mode.
- Deliveries to a tab that just opened wait up to 40 seconds for Claude's
  first turn before calling it dropped.
- `open_accounts` puts a hidden pane back on screen.
- The Loops & schedules section is set apart from the chat: a shaded
  title row, its lines and a divider rule, in rows the chat never uses at
  any panel height. The chat has its own scrollbar on the panel's right
  border (drag the thumb, click the track, or use the wheel), keeps its
  place while new lines arrive, and the wheel goes to the area under the
  pointer.

### Voice
- Direct mode: talk to one tab by voice and return to the assistant on a
  phrase or the wake word. A mic badge on the pane that holds the voice has
  a menu to move it.
- Brainstorm mode (Ctrl-a B or the quick bar): speech is drafted in the
  composer until you say send it, done or that's it. Cancel with undo, have
  it read back or organized. A longer end of speech follows a trailing
  connective (`voice.connective_hold_ms`).

### Tabs
- Archive a tab (Ctrl-a f, tab options, the Tabs menu): an Archived group in
  the tab list, double click to resume, kept in a persistent store. The
  assistant has `archive_tabs` (with a dry run and a confirm plan),
  `list_archived` and `restore_archived`.
- A model bar under each pane switches a tab's model with its own /model,
  queued until a busy tab is idle (Ctrl-a #, `set_tab_model`).

### Panes
- Every pane header has `<` `>` carets like the assistant panel's: narrower
  and wider by a tenth of the row, the neighbour giving or taking the space,
  kept per shape like a border drag. Shift-click or double click for equal
  widths; "pane wider", "pane narrower" and "equal pane widths" in the
  command palette. Hidden when zoomed or with no neighbour.

### Fixed
- The wheel scrolls a pane's history right after a click or a tab switch.
  An agent that turned mouse reporting on from the main screen took every
  wheel event and scrolled nothing, so scrolling only came back after
  typing. On the main screen the history is GodTerm's to scroll (the
  agent still gets the wheel when there is none); on the alternate screen
  the agent gets mouse events, or arrow keys if it did not ask for them.
- The wheel scrolls the tab list by drawn rows anywhere in the list, and
  wheel bursts are coalesced.

## [0.2.10] - 2026-10-12

### Assistant
- The assistant input edits like a text field: a caret that moves by
  character, word, line and row, selection with Shift and the mouse, and
  typing and pasting at the caret. Image chips stay whole.
- The assistant chat takes images: Ctrl-V, an empty paste or a dragged
  image path attaches one, the assistant sees it, and `send_prompt` and
  `open_tab` pass it on to tabs. Images are kept owner only and removed
  after 7 days.

### Resume
- A resume blocked because Claude Code runs that session in the
  background now offers attach, stop or fork, in that same tab (the
  assistant's `fix_resume`). Sessions are matched by their id,
  `open_session` resumes a session on the account where it lives, and
  `read_tab` reads exactly the tab asked for.

### Panes
- Collapse a pane to a one row strip (Ctrl-a _, a click, the View menu
  or by voice) or sideways to a narrow column (Ctrl-a \ or the caret at
  the left of its header). The panes next to it take the space and its
  tabs keep running. View > Expand all brings every pane back, and
  `expand_collapsed_on_focus` makes a collapsed pane open when it gets
  the focus.
- Each pane header has window controls at the top right: minimize (to a
  strip), maximize (zoom, Ctrl-a z) and close (asks first; the account
  stays logged in).
- iTerm2: its cursor guide is turned off while GodTerm runs, so no band
  crosses every pane at the cursor row.

### Tabs
- Tab lists have a search field (fuzzy, by name, session title, folder
  and status) and a Sort menu (including most active and by status);
  `search_tabs` does the same by voice.
- Tab lists resize with Ctrl-a < and >, by dragging, by voice or with
  the `tab_list_columns` setting, up to 64 columns. From 36 columns each
  tab also shows its session's own title.
- Double click a tab for one panel with Move on top and every tab option
  below (rename, session title, color, pin, group, move, duplicate, copy
  session, restart, interrupt, folder actions, close), the same list as
  the right click menu.

### Fixed
- A tab keeps its history when you switch to it from a tab list, so the
  mouse wheel scrolls back through it again.

## [0.2.9] - 2026-10-11

### Terminal
- The UI never waits on the terminal: frames go out through a writer
  thread, so a stalled or slow terminal no longer freezes GodTerm.

### Supervisor
- `godterm supervisor install` adds a launchd watchdog that opens GodTerm
  again after a crash, kill or closed window (every tab comes back, the
  assistant resumes), restarts a GodTerm whose control socket stopped
  answering for 2 minutes, and gives up with a notification after 3
  relaunches in 10 minutes. `godterm supervisor status` and `uninstall`;
  `supervisor.enabled = false` pauses it. macOS.

### Restart
- A restart continues the tabs that were working, and only those. A tab
  waiting on an approval mid turn is continued too and asks again.

### Assistant
- Remote Control tells the truth: turning it on waits for the real
  answer (the link, or why it failed), retries, and heals itself.
  `assistant.remote_control = true` keeps it on and brings it back when
  the bridge drops; the panel title shows Remote while connected.
- The assistant keeps its own claude session across launches, crashes
  and updates (`assistant.resume`, on by default), so the chat continues
  where it was.
- It watches the account it runs on: a warning once per window under
  `assistant.switch_warn_pct`, and under `assistant.switch_at_pct` (or on
  a usage limit) it moves itself to the account of the same provider
  with the most left, conversation and Remote Control kept
  (`assistant.auto_switch`: auto, ask or off).
- It looks inside projects: subprojects, READMEs and recently touched
  files in find, `search_projects` for deeper looks, saved project
  descriptions, and `rename_session` for Claude and Grok sessions.
- A finished request starts with "Done:", then what changed and a short
  explanation. Spoken replies end where they end, with no offer to read
  the rest.
- Answers from tabs always come back, and updates wait for a quiet
  moment instead of cutting in.
- Requests to tabs get receipts: received, started, done, or dropped and
  interrupted, said out loud with an offer to resend.
- A question asked through `open_tab` is reported back.
- The assistant never interrupts a working tab unless you ask it to.
- It knows everything GodTerm already told you, so it does not repeat
  it, and tabs are named by their project.

### Tabs
- Tab rows carry a status label: finished, background, blocked, confirm,
  limit, error or queued. A tab that handed its work to background
  agents shows background, and finished is said only once that work is
  done.

### Voice
- Barge-in needs words, not noise: the reply ducks while the overlap is
  transcribed and stops only on a command word or enough real words.
- Headphone tap (`voice.headphone_tap`, off by default): play/pause on
  headphones or the media key turns the mic on or off, and a tap on opens
  open mic so the next words need no wake word. It never cuts off a
  reply. GodTerm holds Now Playing while it is on, so Music and Spotify
  do not get the press; off or quitting gives it back. With the headset's
  own mic, its mute gesture stops open mic and closing the mic lets the
  headset leave call mode. `godterm tap-test` shows the presses. macOS.
- Voice comes back as it ran: the mode (open mic, wake word, push to
  talk) is restored after a restart. A sleeping open mic stays open mic,
  and the wake word wakes it into open mic again.
- A Bluetooth headset mic that gave no audio through Apple capture is
  recorded with ffmpeg.
- No reopen loop after a settings reload, and no recorder outlives
  GodTerm on quit.

### Fixed
- Windows: saved project descriptions and tab names find their folder
  however the path is spelled; process trees stop at a parent loop.
- Linux and Windows builds: macOS only media key and supervisor parts
  are left out there.

## [0.2.8] - 2026-10-08

### Panes
- Select text inside a pane: drag over it, double click a word, triple
  click a line. The selection stays in that pane and holds while the view
  scrolls; dragging past the top or bottom edge scrolls the history.
  Letting go copies it (with OSC 52 over SSH or when there is no
  clipboard program) and says how many characters were copied. Trailing
  spaces are dropped and wrapped lines join back. Tabs that ask for the
  mouse still get it; hold Shift (or Option) while dragging to select
  there. `Ctrl-a c` copies the selection again. The assistant's
  conversation selects the same way.

### Updates
- A calm chip at the right of the menu bar says when a new version is
  out or ready ("↑ v0.2.8", "↑ Update ready"); it shows in the status
  bar when the menu bar is hidden, and stays still with `splash_motion`
  off or Reduce Motion.
- A click on it, or `Ctrl-a D`, opens Updates: this version, the latest,
  and what's new in every newer version. Download (with the usual
  signature and checksum checks), Restart to update (asks first; every
  tab comes back and resumes its conversation), Release page and Later.
  Homebrew and system installs get their upgrade command instead.
- The assistant can answer "is there an update?" and "what's new?", and
  restarting to update always takes one yes.

### Assistant
- History, Admin, Rules and Prompt have a "‹ Conversation" button (and
  Esc) back to the conversation going on, with a dot or a count for
  replies that came while you were away. History pins the current
  conversation at the top.
- Questions that need your yes (a move, a close) show Yes and No
  buttons. Every dialog's default button, what Enter does, is marked.
- A click outside the assistant panel gives the keys to what was
  clicked: a tab, a pane header, the menu bar. Clicks on the floating
  panel or a dialog never reach the tab behind it.
- The Grok assistant answers faster (a plain reply or a tool call takes
  about 30% less time) and keeps GodTerm's instructions from the first
  turn.

### Splash
- In Terminal.app the start up crystal is drawn with whole cells, so it
  shows without gaps between the rows.

### Fixed
- Prompt delivery presses Enter only once the tab shows the paste, so a
  prompt sent to a busy tab is submitted instead of left in its input.
- Voice "send to tab" and pasting a login code do the same: Enter goes
  once the tab shows the paste.

## [0.2.7] - 2026-10-08

### Usage
- Failover offers: when a tab's account is about to run out (under
  `usage.failover_pct`, 5% by default) or the tab hits a usage limit, the
  status bar offers to move that session to the account of the same
  provider with the most left. `Ctrl-a F`, a click, or "move it" to the
  assistant moves it; "not now" stops offering. `usage.auto_failover`
  can move idle tabs by itself (ask, auto or off). Grok accounts now show
  their usage buckets too.
- One usage request per account, shared by every GodTerm you have open,
  with a real backoff when the usage service asks to slow down; the
  rate limit note only appears once the numbers shown are getting old.

### Assistant
- Pasting into the assistant's input works (it used to go to the pane
  behind it).
- A typed Enter always sends, even on a busy machine (before, a fast
  Enter could become a new line and the request never went).
- Speaker mute separate from the mic (`Ctrl-a O`, "be quiet"), volume
  with `Ctrl-a +` and `-`, and replies to typed messages in text only
  unless `assistant.speak_typed` is on.
- The panel can float over the panes or dock beside them
  (`assistant.panel`: docked, overlay, auto), shows clearly when it has
  the keys, and shows usage per provider in its title and account menu.
- Asking for a session in a folder that does not exist yet creates it
  (inside your home folder) and opens the session there.

### Fixed
- One terminal cursor: it no longer flashes across the screen while
  GodTerm draws, and the grey band left by select mode is cleared.


## [0.2.6] - 2026-10-08

### Assistant
- Remote Control: say "turn on remote control" and you can drive the
  assistant from claude.ai or the Claude app on your phone (it asks once
  first, since anyone on that claude.ai login can then use the assistant
  and its admin tools). The panel shows the session link; turn it off by
  voice or from the ⋯ menu. It works when the assistant runs on Claude,
  not on Grok, and it ends whenever the assistant restarts (switching
  account, provider or model, a reset); GodTerm says so when that
  happens.

### Look
- A start up splash, the glass crystal and the GodTerm wordmark, shown
  once on a new install and once after an update ("updated to vX").
  Settings > General: "Show splash at start" and "Splash animation".


## [0.2.5] - 2026-10-07

### Setup
- Setup that works out of the box: Settings > Setup shows what GodTerm
  needs (Claude Code required, Grok Build optional, the voice pack:
  ffmpeg, whisper.cpp with a model, espeak-ng and the Kokoro files, the
  speaker model) and installs it for you with your package manager
  (Homebrew, apt, dnf, pacman, winget), the official Claude Code and Grok
  installers, or checksum verified downloads. The first click shows the
  exact commands and sizes; the second runs them. Anything that needs
  sudo runs in a visible tab for your password. It opens at start when
  something required is missing; `godterm doctor` prints the same plan.
- A tab whose program is not installed says so and offers to install it.

### Assistant
- The assistant can run on Claude or on Grok, switchable any time from
  its title menu or by voice ("switch to Grok", "use Opus"); the recent
  conversation carries over.
- It can manage your accounts by voice: add MCP servers and plugins to
  one or several accounts (with the sign in), change settings, and add,
  log in or log out accounts. Every change is planned, shown with the
  exact commands, needs your yes, and is logged.
- A redesigned panel: a toolbar that never clips, the account and model in
  the title, tool calls shown as readable chips, and a waiting question
  that turns into "answered" in place.

### Grid
- Close an account to take it out of the grid without logging it out
  (its tabs keep running) and open it again later, by voice ("close the
  grok accounts", "only account 2 and 3") or from View > Closed accounts.
- Any split layout by voice ("two columns", "big left with the rest
  stacked"), saved across restarts.

### Fixed
- The test run could crash after all tests passed (a speaker started
  during a test).


## [0.2.4] - 2026-10-07

### Self update
- Update signatures are now required by default
  (`update.require_signature = true`): an update is installed only if the
  release's SHA256SUMS carries a valid signature from GodTerm's release
  key. A release without one is still reported by the check, but never
  downloaded or installed ("release vX is not signed; refusing to update.
  Set update.require_signature = false to override"). `--force` lifts only
  the downgrade guard, never the signature check. Every release from 0.2.2
  is signed, so updates keep working.
- Settings > General: "Require signed updates" (turning it off is not
  recommended).

### Voice
- Fixed: saying the wake word alone ("hey god") did nothing after a pause
  or in open mic; it now always answers, in every mode.


## [0.2.3] - 2026-10-07

### Fixed
- The assistant failed on tool heavy replies with "API Error: Claude's
  response exceeded the 300 output token maximum": its reply limit
  (`assistant.max_output_tokens`) now defaults to 8192, and a reply that
  still hits the limit is retried once with twice the limit (then a plain
  message instead of an API error).


## [0.2.2] - 2026-10-07

### Self update
- GodTerm checks GitHub Releases at start and every 6 hours (`[update]`
  enabled, channel, auto_download, require_signature, check_hours) and
  downloads the update for your platform in the background.
- Every update is verified before it is used: its sha256 against the
  release's SHA256SUMS, the minisign signature of SHA256SUMS made with the
  release key, and on macOS the Developer ID code signature.
- Installed side by side in `~/.godterm/versions/<version>` and switched
  with one atomic rename; the previous version is kept. "Restart to
  update" saves your tabs and restarts into the new version with every tab
  restored. The app bundle, AppImage and the Windows installer are updated
  the same way; Homebrew, deb and rpm installs are told the command to
  run instead.
- `godterm update` (`--check`, `--rollback`, `--force`), a status bar chip,
  Settings > About (Check now, Restart to update, Skip this version),
  `Ctrl-a N`, and the assistant's restart_to_update tool.

### Release
- Every release's SHA256SUMS is signed (`SHA256SUMS.minisig`).


## [0.2.1] - 2026-10-07

### Assistant
- "Ask the agent" delegates: one prompt to the tab, nothing read first,
  and the tab's answer is told back to you in a sentence or two when its
  turn ends (it waits while you talk or listening is paused, batches
  answers, gives up after `assistant.answer_wait_min`, and "never mind"
  cancels).
- Status questions start from the tab's own conversation (a new
  `recent_turns` tool); files are read only when you ask about the code.
- No spoken narration: "Let me...", "I'll check..." are dropped from
  speech and shown dim, and nothing before the last tool call is spoken.
- Spoken answers stop after two sentences (`assistant.spoken_sentences`)
  with "Want the rest?"; saying "more" speaks the rest without a new turn.

### Look
- The app icon is the blue crystal, the same as the site and the README
  (macOS app and DMG, the Windows exe and installer, the Linux desktop
  icon).

### Docs and release
- The README says what is local and what optional Grok voice sends to
  xAI.
- Release downloads also have version-less names (for example
  `GodTerm-macos-universal.dmg`), so `releases/latest/download/<name>`
  links keep working across versions.


### Voice
- Background voices: a speaker lock that only accepts your enrolled voice
  (WeSpeaker ResNet34, `godterm voice install-speaker`, Settings > Voice
  and Audio > Train my voice), a near field gate for far away speech,
  Apple voice processing capture on macOS (echo cancellation, noise
  suppression, Voice Isolation via Open macOS mic modes) and RNNoise
  noise suppression. Rejections show in the voice strip and log.

## [0.2.0] - 2026-10-07

The first public release, under the MIT License. claudego is now GodTerm.

### Distribution
- Signed and notarized macOS builds for universal, Apple silicon (arm64)
  and Intel (x86_64): `GodTerm.app` in a DMG and the CLI in a zip each.
- Linux builds for x86_64 and aarch64 as tar.gz, `.deb`, `.rpm` and
  AppImage.
- Windows x86_64: a portable zip and a per user installer (Start menu,
  PATH). The control socket uses AF_UNIX on Windows 10 1803 and newer.
- SHA256SUMS for every artifact.
- `godterm --version` prints the git commit and build date.
- A private Homebrew tap with a formula (CLI) and a cask (app).

### Sessions and accounts
- Any number of Claude accounts side by side, each with its own config
  folder and keychain login, with layouts, paging, split and hidden panes.
- Tabs per account with a New Tab dialog built around a dated folder and
  recent paths, an overview, activity detection and restore on restart
  (eager, staggered).
- Move a live tab to another account and continue the conversation there.
- Bring a session running elsewhere into GodTerm (take over or copy),
  checking scheduled loops before recreating them.
- Sessions from the main `~/.claude`, with copy and move between sources,
  honest token totals and a persisted index.
- `godterm migrate-accounts` moves account folders into
  `~/.godterm/accounts`, carrying each keychain login.
- The claudego to GodTerm rename migrates every login.
- Grok Build accounts and tabs, with usage read from the real billing reply.

### Usage and approvals
- 5 hour and weekly plan usage under each pane and on the dashboard, with
  gradient, banded or mono colors, and back off from 429s.
- An approvals queue across all accounts, and answers to prompts by
  reading the options claude shows.
- macOS notifications for background tabs that need approval or finish.
- A loops view for scheduled prompts in running tabs.

### Interface
- A menu bar (Tabs, View, Voice, Settings) that behaves like macOS, every
  action clickable through a hit region registry, a command palette, a
  tour, clickable help and a labeled screen map.
- A Settings screen that edits `config.toml` live, and live reload of
  `config.toml`.
- Pane headers with label, folder and email; privacy mode hides emails.
- A sidebar listing each pane's tabs on the left, right or top.
- Memory saver, buffer settings and pausing idle background tabs.
- Remembered window position that copes with missing monitors.
- An app icon (crystal core) and `godterm install` / `uninstall` for
  `GodTerm.app` and the `godterm` command.

### Voice
- Local hands free voice control across all sessions: push to talk, wake
  word, open mic, with a live level meter, partial transcripts and a log.
- Whisper (whisper.cpp) or Apple on-device recognition, with `stt-eval`.
- Talk back with Kokoro v1.0 in Rust, sentence by sentence, with barge in.
- A natural language assistant that operates GodTerm on a chosen account:
  opens tabs, prompts them, follows moves and reports delivery.

### Reliability
- Never blocks the UI on child IO, survives output floods, cleans up every
  child on exit, crash recovery and logging, hardened parsers, PTY
  integration tests, and a guided first run setup with `godterm doctor`.
- Tabs start in bypass permissions mode by default (changeable), and tab
  folders are trusted automatically.
- Claude Code session markers never leak into child claudes, and Grok tabs
  keep the user's Claude hooks out.
- The control socket accepts `user_says` only in test control mode.

## [0.1.0] - 2026-10-05

- claudego: config, credentials, usage, sessions, PTY panes and the TUI.

[Unreleased]: https://github.com/daniel-farina/godterm/compare/v0.2.11...HEAD
[0.2.11]: https://github.com/daniel-farina/godterm/compare/v0.2.9...v0.2.11
[0.2.10]: https://github.com/daniel-farina/godterm/compare/v0.2.9...v0.2.10
[0.2.9]: https://github.com/daniel-farina/godterm/compare/v0.2.8...v0.2.9
[0.2.8]: https://github.com/daniel-farina/godterm/compare/v0.2.7...v0.2.8
[0.2.7]: https://github.com/daniel-farina/godterm/compare/v0.2.6...v0.2.7
[0.2.6]: https://github.com/daniel-farina/godterm/compare/v0.2.5...v0.2.6
[0.2.5]: https://github.com/daniel-farina/godterm/compare/v0.2.4...v0.2.5
[0.2.4]: https://github.com/daniel-farina/godterm/compare/v0.2.3...v0.2.4
[0.2.3]: https://github.com/daniel-farina/godterm/compare/v0.2.2...v0.2.3
[0.2.2]: https://github.com/daniel-farina/godterm/compare/v0.2.1...v0.2.2
[0.2.1]: https://github.com/daniel-farina/godterm/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/daniel-farina/godterm/releases/tag/v0.2.0
[0.1.0]: https://github.com/daniel-farina/godterm/commits/v0.2.0
