#!/bin/bash
# Install a launchd agent that calls `cs notify` at the five touchpoints.
# Manual install only; re-run after moving the cs binary.
set -euo pipefail

LABEL="com.hicooper.portfolio.reminders"
PLIST="${PORTFOLIO_REMINDERS_PLIST:-$HOME/Library/LaunchAgents/$LABEL.plist}"
LOG="$HOME/Library/Logs/portfolio-reminders.log"

CS_BIN="$(command -v cs || true)"
if [ -z "$CS_BIN" ]; then
  CS_BIN="$HOME/Projects/portfolio/target/release/cs"
fi
if [ ! -x "$CS_BIN" ]; then
  echo "error: cs not found (looked in PATH and $HOME/Projects/portfolio/target/release/cs)" >&2
  echo "build it with: cargo build --release, then link it: ln -sf \"\$PWD/target/release/cs\" ~/.local/bin/cs" >&2
  exit 1
fi
# Absolute path is required by launchd.
case "$CS_BIN" in
  /*) ;;
  *) CS_BIN="$(cd "$(dirname "$CS_BIN")" && pwd)/$(basename "$CS_BIN")" ;;
esac

xml_escape() {
  printf '%s' "$1" | sed -e 's/&/\&amp;/g' -e 's/</\&lt;/g' -e 's/>/\&gt;/g' -e 's/"/\&quot;/g'
}

mkdir -p "$(dirname "$PLIST")" "$(dirname "$LOG")"

cat >"$PLIST" <<PLIST_EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>
  <string>$LABEL</string>
  <key>ProgramArguments</key>
  <array>
    <string>$(xml_escape "$CS_BIN")</string>
    <string>notify</string>
  </array>
  <key>StartCalendarInterval</key>
  <array>
    <dict><key>Hour</key><integer>9</integer><key>Minute</key><integer>30</integer></dict>
    <dict><key>Hour</key><integer>11</integer><key>Minute</key><integer>30</integer></dict>
    <dict><key>Hour</key><integer>14</integer><key>Minute</key><integer>0</integer></dict>
    <dict><key>Hour</key><integer>16</integer><key>Minute</key><integer>0</integer></dict>
    <dict><key>Hour</key><integer>17</integer><key>Minute</key><integer>30</integer></dict>
  </array>
  <key>RunAtLoad</key>
  <false/>
  <key>StandardOutPath</key>
  <string>$(xml_escape "$LOG")</string>
  <key>StandardErrorPath</key>
  <string>$(xml_escape "$LOG")</string>
</dict>
</plist>
PLIST_EOF

if [ "${PORTFOLIO_REMINDERS_NO_LOAD:-0}" = "1" ]; then
  echo "wrote $PLIST (skipped launchctl: PORTFOLIO_REMINDERS_NO_LOAD=1)"
  exit 0
fi

if ! command -v launchctl >/dev/null 2>&1; then
  echo "error: launchctl not found; this script only supports macOS" >&2
  exit 1
fi

# Replace any previous agent, then load this plist.
launchctl bootout "gui/$UID/$LABEL" 2>/dev/null || true
launchctl bootstrap "gui/$UID" "$PLIST"
launchctl enable "gui/$UID/$LABEL"

echo "installed $LABEL"
echo "cs:     $CS_BIN"
echo "plist:  $PLIST"
echo "log:    $LOG"
echo "windows: 09:30 11:30 14:00 16:00 17:30"
