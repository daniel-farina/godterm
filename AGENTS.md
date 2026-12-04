# Agent Notes for GodTerm

## Restarting GodTerm from inside a GodTerm tab

**NEVER** launch `godterm --headless --web` (or `godterm`) directly from an agent tab's inherited shell environment without resetting `HOME`.

Harnesses such as **Antigravity** and **Cursor** run inside an isolated account sandbox where `HOME` is set to `~/.godterm/accounts/<account>` (for example `/Users/<user>/.godterm/accounts/account-8`). Spawning `godterm --headless --web` with that `HOME` boots a rogue nested instance under `.../accounts/<account>/.godterm` with a brand-new `web-token` and steals ports `7878`/`7880`, locking the user out of `GodTerm.app` on the "Sign in to GodTerm" screen and causing `com.godterm.supervisor` to hit its crash rate limit.

### Safe ways to restart after rebuilding

1. **Preferred:** use the built-in `restart_to_update` flow, or let the user reopen `GodTerm.app`.
2. **If restarting from a shell inside a GodTerm tab**, explicitly resolve the real user home (e.g. via `dscl` / `getent`, not `$HOME`) and relaunch `GodTerm.app` (or set `HOME=/Users/<real-user>` and `GODTERM_HOME=/Users/<real-user>/.godterm`):

   ```sh
   REAL_HOME="$(dscl . -read "/Users/$(id -un)" NFSHomeDirectory | awk '{print $2}')"
   HOME="$REAL_HOME" GODTERM_HOME="$REAL_HOME/.godterm" open "$REAL_HOME/Applications/GodTerm.app"
   ```

`datapath::validate` also refuses to use a data path nested inside `.../accounts/<account>` as a safety net.
