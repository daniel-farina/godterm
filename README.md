<p align="center">
  <img src="assets/icon_256.png" width="112" height="112" alt="GodTerm">
</p>

<h1 align="center">GodTerm</h1>

<p align="center">
  <strong>All your coding agents. Multiple accounts. Voice &amp; mobile built in.</strong>
</p>

<p align="center">
  Run <strong>Claude Code</strong>, <strong>Grok Build</strong>, <strong>Google Antigravity</strong>, <strong>OpenAI Codex</strong>, <strong>Cursor CLI</strong> and <strong>OpenCode</strong> side by side — each on its own account, with cross-provider handoff, live quotas, a Chat + Terminal mobile web app, and a local voice assistant.
</p>

<p align="center">
  <a href="https://github.com/daniel-farina/godterm/releases/latest"><img src="https://img.shields.io/github/v/release/daniel-farina/godterm?label=release" alt="Latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue.svg" alt="MIT License"></a>
  <a href="https://github.com/daniel-farina/godterm/actions/workflows/ci.yml"><img src="https://github.com/daniel-farina/godterm/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://godterm.com"><img src="https://img.shields.io/badge/site-godterm.com-111317" alt="godterm.com"></a>
</p>

<p align="center">
  <a href="https://godterm.com/#demo"><img src="docs/media/demo-poster.jpg" width="820" alt="GodTerm demo: click to watch"></a>
  <br>
  <sub><a href="https://godterm.com/#demo">Watch the 2-minute demo</a> · <a href="https://github.com/daniel-farina/godterm/releases/download/v0.2.0/godterm-demo.mp4">Download MP4 (1080p)</a> · 100% open source · No telemetry · Zero lock-in</sub>
</p>

---

## Keep the agents and sessions you already have

GodTerm is **non-destructive**: every pane runs your real CLI (`claude`, `grok`, `agy`, `codex`, `cursor`, `opencode`) with its own login and transcripts. Nothing is re-hosted or locked in — you just gain multi-account isolation, cross-provider handoff, voice control, and mobile access on top.

| Provider | Multi-Account Isolation | Cross-Provider Move / Duplicate | Live Usage & Pace | Voice & Web/Mobile |
| --- | :---: | :---: | :---: | :---: |
| **Claude Code** (`claude`) | Per-account config dir & login | Native + Handoff | 5h & Weekly + Pace | Full |
| **Grok Build** (`grok`) | Per-account home & login | Native + Handoff | Account status | Full |
| **Google Antigravity** (`agy`) | Per-account home & Google login | Universal Handoff | CLI quota & pace | Full |
| **OpenAI Codex** (`codex`) | Per-account `CODEX_HOME` | Universal Handoff | Account status | Full |
| **Cursor CLI** (`cursor`) | Native shared login | Universal Handoff | Account status | Full |
| **OpenCode** (`opencode`) | Native shared login | Universal Handoff | Account status | Full |

---

## Why developers switch to GodTerm

- **Many accounts, zero dead ends.** Run multiple Claude, Grok, Antigravity and Codex accounts side by side in a split grid. When one account hits a rate limit, **Move** or **Duplicate** the running conversation to another account — or even **across CLI providers** (e.g. Claude → Antigravity or Grok) with automatic private handoff files and continuation prompts.
- **Radial quota dock & burn-rate pace ticks.** See remaining capacity across every provider at a glance in the sidebar dock (with working shimmer and amber input badges), plus **pace ticks** on every 5h/weekly bar showing whether you're burning faster or slower than your reset clock and your pooled multi-account headroom.
- **Chat View + Live Terminal (Desktop & Mobile PWA).** Flip any tab in GodTerm Web between a full interactive terminal and a clean **Chat / Reader View** with markdown bubbles, collapsed tool-call traces, tappable **Input Requested** approval cards, image paste, and a visible, editable **Queued Messages Tray** (edit, reorder, remove, or send immediately).
- **3-second QR phone pairing + Passkeys.** Enable GodTerm Web (`godterm --web`), open **Settings → Remote access**, and scan a locally generated **QR code** with your iPhone or Android camera to connect over Tailscale with Face ID / Touch ID passkey protection and push notifications.
- **Hands-free local voice assistant.** Push-to-talk, wake word, or open mic with echo reference and barge-in. Local by default (`whisper.cpp` or Apple on-device speech + `Kokoro` / `say`, plus optional Grok voice). Ask in plain English: *"open a tab on account two in api and run the tests"* or *"move this tab to Antigravity"*.
- **Built for real multi-agent workflows.** Two-line sidebar rows with automatic one-line task summaries, scheduled loops & recurring jobs, per-tab proxy / Tailscale exit-node routes, embedded browser + BrowserSkill, Git status/commit/push, Apps catalog, and an approvals queue across every account.
- **Private by design.** No telemetry, no GodTerm account, no cloud relay required. Everything stays in `~/.godterm`. Tabs launch with `DO_NOT_TRACK=1`, and Privacy mode hides emails for screen sharing.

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
godterm          # guided 3-step setup: Voice -> First account -> Sign in
godterm --web    # start with the Desktop + Mobile web app on 127.0.0.1:7878
godterm --demo   # try GodTerm with sample accounts and live demo tabs
```

- Press `Ctrl-a A` anytime to add another account (Claude, Grok, Antigravity, Codex, Cursor or OpenCode).
- Press `Ctrl-a :` to open the command palette by plain words (`move`, `new tab`, `usage`, `loops`).
- Press `Ctrl-a ?` for every shortcut.

---

## Documentation

- **[Full Reference Guide](docs/GUIDE.md)** — Voice control, Live map, loops, layouts, assistant tools, BrowserSkill, Git, keys, configuration, memory saver, and building from source.
- **[CLI Harnesses](docs/CLI_HARNESSES.md)** — Per-provider setup for Claude, Grok, Antigravity, Codex, Cursor, and OpenCode.
- **[GodTerm Web & Mobile](docs/WEB_APP.md)** — Remote access, QR pairing, passkeys, push notifications, and mobile PWA.
- **[Sync](docs/SYNC.md)** — Multi-machine session sync and handoff.
- **[Security](SECURITY.md)** — Threat model, isolation boundaries, and reporting.

## License

[MIT](LICENSE)
