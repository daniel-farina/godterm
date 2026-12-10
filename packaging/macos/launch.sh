#!/bin/sh
export PATH="$HOME/.cargo/bin:$HOME/.local/bin:$HOME/.bun/bin:/opt/homebrew/bin:/usr/local/bin:$PATH"
res="$(cd "$(dirname "$0")" && pwd)"
bin="$(cd "$res/../MacOS" && pwd)/godterm-cli"
run="$res/run.sh"
# Strip Claude Code nested-session markers.
for v in $(env | sed -nE 's/^(CLAUDECODE|CLAUDE_CODE_[A-Za-z0-9_]*|CLAUDE_PID|CLAUDE_EFFORT)=.*/\1/p'); do
  unset "$v"
done

if [ "${1:-}" = "--backend-only" ]; then
  nohup "$bin" --headless --web >/dev/null 2>&1 </dev/null &
  exit 0
fi

if [ "${1:-}" = "--ensure-backend" ]; then
  mode="$("$bin" app-mode 2>/dev/null || echo gui)"
  if [ "$mode" != "gui" ]; then
    printf 'tui\n'
    exit 0
  fi
  url="$("$bin" gui-url 2>/dev/null || true)"
  port="$(printf '%s' "$url" | sed -nE 's|^http://127\.0\.0\.1:([0-9]+)/.*|\1|p')"
  [ -n "$port" ] || port=7878
  if ! /usr/bin/nc -z 127.0.0.1 "$port" >/dev/null 2>&1; then
    nohup "$bin" --headless --web >/dev/null 2>&1 </dev/null &
    i=0
    while [ "$i" -lt 50 ]; do
      /usr/bin/nc -z 127.0.0.1 "$port" >/dev/null 2>&1 && break
      sleep 0.1
      i=$((i + 1))
    done
  fi
  printf '%s\n' "$url"
  exit 0
fi

if [ "${1:-}" != "--tui" ]; then
  mode="$("$bin" app-mode 2>/dev/null || echo gui)"
  if [ "$mode" = "gui" ]; then
    url="$("$bin" gui-url 2>/dev/null || true)"
    port="$(printf '%s' "$url" | sed -nE 's|^http://127\.0\.0\.1:([0-9]+)/.*|\1|p')"
    [ -n "$port" ] || port=7878
    if ! /usr/bin/nc -z 127.0.0.1 "$port" >/dev/null 2>&1; then
      nohup "$bin" --headless --web >/dev/null 2>&1 </dev/null &
      i=0
      while [ "$i" -lt 50 ]; do
        /usr/bin/nc -z 127.0.0.1 "$port" >/dev/null 2>&1 && break
        sleep 0.1
        i=$((i + 1))
      done
    fi
    if [ -n "$url" ]; then
      if [ -d "/Applications/Google Chrome.app" ]; then
        open -na "Google Chrome" --args --user-data-dir="$HOME/.godterm/chrome-app" --disable-extensions --no-first-run --no-default-browser-check --app="$url" >/dev/null 2>&1 && exit 0
      fi
      open "$url" >/dev/null 2>&1 && exit 0
    fi
  fi
fi

# TUI mode (or fallback): focus existing terminal window, else open one.
if "$bin" window focus >/dev/null 2>&1; then
  exit 0
fi
bounds="$("$bin" window place 2>/dev/null | head -1)"
set -- $bounds
if [ -d "/Applications/iTerm.app" ] || [ -d "$HOME/Applications/iTerm.app" ]; then
  osascript - "$run" "${1:-}" "${2:-}" "${3:-}" "${4:-}" <<'OSA'
on run argv
  set cmd to quoted form of (item 1 of argv)
  tell application "iTerm"
    activate
    set w to (create window with default profile command cmd)
    if (item 2 of argv) is not "" then
      set bounds of w to {(item 2 of argv) as integer, (item 3 of argv) as integer, (item 4 of argv) as integer, (item 5 of argv) as integer}
    end if
  end tell
end run
OSA
else
  osascript - "$run" "${1:-}" "${2:-}" "${3:-}" "${4:-}" <<'OSA'
on run argv
  tell application "Terminal"
    activate
    do script quoted form of (item 1 of argv)
    if (item 2 of argv) is not "" then
      set bounds of front window to {(item 2 of argv) as integer, (item 3 of argv) as integer, (item 4 of argv) as integer, (item 5 of argv) as integer}
    end if
  end tell
end run
OSA
fi
