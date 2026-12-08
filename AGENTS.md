# Agent Notes for GodTerm

## Restarting GodTerm from inside a GodTerm tab

**NEVER** launch `godterm --headless --web` (or `godterm`) directly from an agent tab's inherited shell environment without resetting `HOME`.

Harnesses such as **Antigravity** and **Cursor** run inside an isolated account sandbox where `HOME` is set to `~/.godterm/accounts/<account>` (for example `/Users/<user>/.godterm/accounts/account-8`). Spawning `godterm --headless --web` with that `HOME` boots a rogue nested instance under `.../accounts/<account>/.godterm` with a brand-new `web-token` and steals ports `7878`/`7880`, locking the user out of `GodTerm.app` on the "Sign in to GodTerm" screen and causing `com.godterm.supervisor` to hit its crash rate limit.

### Safe ways to restart after rebuilding

1. **Preferred:** use the built-in `restart_to_update` flow, or let the user reopen `GodTerm.app`.
2. **Installing a local build on macOS — NEVER copy a staged release `.app` over `~/Applications/GodTerm.app`:**
   - The user's `~/Applications/GodTerm.app` is the native Cocoa/WKWebView GUI launcher installed by `godterm install` (`src/install.rs` + `src/mac_app.m`), which points at `<repo>/target/release/godterm`.
   - Overwriting `~/Applications/GodTerm.app` with `dist/release/stage/macos/*/GodTerm.app` replaces the native GUI app (and previously even clobbered `Contents/MacOS/GodTerm` on case-insensitive APFS).
   - Instead, update `./target/release/godterm` (via `cargo build --release` or copying the standalone signed CLI binary `dist/release/stage/macos/arm64/godterm-<ver>-macos-arm64/godterm`) and run `godterm install` with the real user `HOME`:

   ```sh
   REAL_HOME="$(dscl . -read "/Users/$(id -un)" NFSHomeDirectory | awk '{print $2}')"
   HOME="$REAL_HOME" GODTERM_HOME="$REAL_HOME/.godterm" ./target/release/godterm install
   ```

3. **If restarting from a shell inside a GodTerm tab**, explicitly resolve the real user home (e.g. via `dscl` / `getent`, not `$HOME`) and relaunch `GodTerm.app` (or set `HOME=/Users/<real-user>` and `GODTERM_HOME=/Users/<real-user>/.godterm`):

   ```sh
   REAL_HOME="$(dscl . -read "/Users/$(id -un)" NFSHomeDirectory | awk '{print $2}')"
   HOME="$REAL_HOME" GODTERM_HOME="$REAL_HOME/.godterm" open "$REAL_HOME/Applications/GodTerm.app"
   ```

4. **Case-insensitive APFS rule for macOS `.app` bundles:** never place both `GodTerm` and `godterm` in `Contents/MacOS/` — on default macOS APFS they refer to the same file. Keep the app launcher as `Contents/MacOS/GodTerm` and the bundled CLI as `Contents/MacOS/godterm-cli`.

`datapath::validate` also refuses to use a data path nested inside `.../accounts/<account>` as a safety net.

## Qwen Chat Privacy Rule

**NEVER** open, read, or interact with Qwen chats/tabs unless the user explicitly allows or requests it for that specific task.
