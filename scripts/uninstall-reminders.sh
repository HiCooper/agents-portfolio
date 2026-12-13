#!/bin/bash
# Remove the launchd reminder agent. Keeps cs and the database untouched.
set -euo pipefail

LABEL="com.hicooper.portfolio.reminders"
PLIST="${PORTFOLIO_REMINDERS_PLIST:-$HOME/Library/LaunchAgents/$LABEL.plist}"

if command -v launchctl >/dev/null 2>&1; then
  launchctl bootout "gui/$UID/$LABEL" 2>/dev/null || true
else
  echo "warning: launchctl not found; removing the plist only" >&2
fi

rm -f "$PLIST"
echo "removed $LABEL"
echo "plist: $PLIST"
