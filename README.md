<p align="center">
  <img src="assets/icon_256.png" width="112" height="112" alt="GodTerm">
</p>

<h1 align="center">GodTerm</h1>

<p align="center">
  <strong>All your coding agents — cloud &amp; local. Multiple accounts. Voice, Web &amp; iOS built in.</strong>
</p>

<p align="center">
  Run <strong>Claude Code</strong>, <strong>OpenAI Codex</strong>, <strong>Google Antigravity</strong>, <strong>Grok Build</strong>, <strong>Cursor CLI</strong>, <strong>OpenCode</strong>, and <strong>Local Qwen4</strong> side by side — each isolated on its own account, with cross-provider handoff, live quota rings, a Desktop + Mobile Web UI, native iOS companion, and a local voice assistant.
</p>

<p align="center">
  <a href="https://github.com/daniel-farina/godterm/releases/latest"><img src="https://img.shields.io/github/v/release/daniel-farina/godterm?label=release" alt="Latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue.svg" alt="MIT License"></a>
  <a href="https://github.com/daniel-farina/godterm/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/daniel-farina/godterm/ci.yml?branch=main&label=CI" alt="CI"></a>
  <a href="https://godterm.com"><img src="https://img.shields.io/badge/site-godterm.com-111317" alt="godterm.com"></a>
</p>

<p align="center">
  <a href="https://godterm.com"><img src="docs/media/web-ui-hero.png" width="900" alt="GodTerm Web UI — 2x2 split workspace with Claude Code, Local Qwen4, Antigravity Chat View, and OpenAI Codex"></a>
  <br>
  <sub><strong>GodTerm Web &amp; Desktop UI</strong> · 2×2 split workspace with live terminals, Chat View approvals, radial quota dock, local Qwen4, and voice control · <a href="https://godterm.com/#demo">Watch demo</a> · 100% open source · No telemetry</sub>
</p>

---

## Supported Harnesses & Local Models

<p align="center">
  <img src="docs/media/harnesses-banner.png" width="900" alt="Supported coding agent harnesses: Claude Code, OpenAI Codex, Google Antigravity, Grok Build, Cursor CLI, OpenCode, and Local Qwen4">
</p>

GodTerm is **non-destructive**: every pane runs your real CLI (`claude`, `codex`, `agy`, `grok`, `cursor`, `opencode`, `qwen`) with its own login and transcripts. Nothing is re-hosted or locked in — you gain multi-account isolation, cross-provider handoff, local Qwen4 orchestration, voice control, and mobile access on top.

| Harness / Model | Isolation &amp; Auth | Cross-Provider Move / Duplicate | Live Quota &amp; Status | Web, iOS &amp; Voice |
| --- | :---: | :---: | :---: | :---: |
| **Claude Code** (`claude`) | Per-account config dir &amp; login | Native + Handoff | 5h &amp; Weekly + Pace | Full |
| **OpenAI Codex** (`codex`) | Per-account `CODEX_HOME` | Universal Handoff | Account quota &amp; pace | Full |
| **Google Antigravity** (`agy`) | Per-account home &amp; Google login | Universal Handoff | CLI quota &amp; pace | Full |
| **Grok Build** (`grok`) | Per-account home &amp; login | Native + Handoff | Account status | Full |
| **Cursor CLI** (`cursor`) | Native shared login | Universal Handoff | Account status | Full |
| **OpenCode** (`opencode`) | Native shared login | Universal Handoff | Account status | Full |
| **Local Qwen4** (`Qwen4-35B-A3B`) | 100% local via **Claude Code**, **OpenCode**, or **Qwen Code** | Universal Handoff | Unlimited local · tok/s | Full |

---

## Why developers switch to GodTerm

- **Run Local Qwen4 with 1-click setup.** Launch `Qwen4-35B-A3B` completely privately on your own hardware using **Claude Code** (default, via local Anthropic-compatible oMLX endpoint), **OpenCode**, or **Qwen Code**. GodTerm verifies every dependency automatically and offers 1-click installation &amp; configuration on **Apple Silicon (oMLX)** plus ready-to-run **Linux / Windows** (`vLLM` / `llama-server`) scripts.
- **Many accounts, zero dead ends.** Run multiple Claude, Codex, Antigravity, and Grok accounts side by side in 1, 2, or 4 split panes with numbered sidebar focus badges (`1`–`4`). When an account hits a rate limit, **Move** or **Duplicate** the live session to another account — or **across CLI providers** — with automatic private handoff summaries.
- **Radial quota dock &amp; live harness switcher.** Glance at remaining capacity across every provider in the sidebar dock (with working shimmer, amber approval dots, Qwen4 harness corner badge, and a live caption strip showing the active or hovered harness/model). Click to filter, Shift/⌘-click to multi-select, or right-click for quick actions.
- **Desktop Web UI, Mobile PWA &amp; Native iOS App.** Flip any tab between a full xterm.js **Live Terminal** and a clean **Chat / Reader View** with markdown bubbles, collapsed tool traces, tappable **Input Requested** approval cards, image attachments, zero-lag mobile composer, and an editable **Queued Messages Tray**.
- **3-second QR phone pairing + Passkeys.** Start `godterm --web`, open **Settings → Remote access**, and scan the locally generated **QR code** from your iPhone or Android device to connect over Tailscale with Face ID / Touch ID passkeys and push notifications.
- **Hands-free local voice assistant.** Push-to-talk, wake word, or open mic with echo reference and barge-in — local by default (`whisper.cpp` / Apple on-device speech + `Kokoro` / `say`, plus optional Grok voice) and native Voice Mode on iOS. Ask naturally: *"open a Qwen4 tab in api and run the tests"* or *"move this tab to Antigravity"*.
- **Built for serious multi-agent workflows.** Git **worktree** creation per tab, inline **Diff Drawer** with stage/commit/push, **Batch Approvals** across every tab, scheduled loops &amp; recurring jobs, per-tab proxy / Tailscale exit-node routing, embedded browser, and Apps catalog.
- **Private by design.** No telemetry, no GodTerm account, no cloud relay required. Everything stays in `~/.godterm`. Tabs launch with `DO_NOT_TRACK=1`, and Privacy mode masks account emails for screen sharing.

---

## Install

Every release ships verified `SHA256SUMS` + Minisign signatures. macOS builds are **Developer ID signed and Apple notarized**.

### macOS (Homebrew)
```sh
brew install --cask daniel-farina/godterm/godterm   # GodTerm.app + godterm CLI
brew install daniel-farina/godterm/godterm          # CLI only
```

### macOS (DMG)
Download `GodTerm-<version>-macos-universal.dmg` (or `arm64` / `x86_64`) from [GitHub Releases](https://github.com/daniel-farina/godterm/releases/latest) and drag **GodTerm** to Applications.

### Linux
```sh
# Debian / Ubuntu (22.04+)
sudo apt install ./godterm_<version>_amd64.deb      # or _arm64.deb

# Fedora / RHEL 9+ / openSUSE
sudo dnf install ./godterm-<version>-1.x86_64.rpm   # or .aarch64.rpm

# Any Linux (AppImage or Homebrew)
chmod +x GodTerm-<version>-x86_64.AppImage && ./GodTerm-<version>-x86_64.AppImage
brew install daniel-farina/godterm/godterm
```

### Windows (10/11 x64)
Run `GodTerm-<version>-windows-x64-setup.exe` or unzip `godterm-<version>-x86_64-pc-windows-msvc.zip` from [GitHub Releases](https://github.com/daniel-farina/godterm/releases/latest).

---

## Quick Start

```sh
godterm          # guided setup: Voice -> First account -> Sign in
godterm --web    # launch with the Desktop + Mobile Web UI on 127.0.0.1:7878
godterm --demo   # try GodTerm with sample accounts and live demo tabs
```

- Press `Ctrl-a A` anytime to add an account (Claude, Codex, Antigravity, Grok, Cursor, OpenCode, or Local Qwen4).
- Press `Ctrl-a :` to open the command palette (`move`, `new tab`, `usage`, `loops`, `qwen4`).
- Press `Ctrl-a ?` for all shortcuts.

---

## Documentation

- **[Full Reference Guide](docs/GUIDE.md)** — Voice control, Live map, loops, layouts, assistant tools, Git worktrees, keys, configuration, memory saver, and building from source.
- **[CLI Harnesses](docs/CLI_HARNESSES.md)** — Per-provider setup for Claude, Codex, Antigravity, Grok, Cursor, OpenCode, and Local Qwen4.
- **[GodTerm Web &amp; Mobile](docs/WEB_APP.md)** — Remote access, QR pairing, passkeys, push notifications, mobile PWA, and native iOS companion.
- **[Sync](docs/SYNC.md)** — Multi-machine session sync and handoff.
- **[Security](SECURITY.md)** — Threat model, isolation boundaries, and reporting.

## License

[MIT](LICENSE)
