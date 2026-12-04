# Agent Notes for GodTerm

See [AGENTS.md](./AGENTS.md).

## Restarting GodTerm from inside a GodTerm tab

**NEVER** launch `godterm --headless --web` (or `godterm`) directly from an agent tab's inherited shell environment without resetting `HOME`.

Harnesses like **Antigravity** and **Cursor** run with `HOME=~/.godterm/accounts/<account>`. Starting `godterm` with that `HOME` creates a rogue nested `.godterm` folder with a different `web-token`, steals ports `7878`/`7880`, and locks the user out on the **"Sign in to GodTerm"** screen.

Always resolve the real user home before restarting (or use `restart_to_update`):

```sh
REAL_HOME="$(dscl . -read "/Users/$(id -un)" NFSHomeDirectory | awk '{print $2}')"
HOME="$REAL_HOME" GODTERM_HOME="$REAL_HOME/.godterm" open "$REAL_HOME/Applications/GodTerm.app"
```
