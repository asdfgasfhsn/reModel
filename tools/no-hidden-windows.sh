#!/bin/sh
# Claude Code PreToolUse hook (.claude/settings.json): refuse a Bash command
# that starts a program on a hidden Hyprland workspace by hand. Such windows
# were left running, each holding about 300 MiB of GPU memory, until the card
# filled and the desktop went down. `make hidden-play` runs the player unseen
# for a fixed time and waits for it, so none is left behind.
cmd=$(jq -r '.tool_input.command // empty')
case $cmd in
*hyprctl*) ;;
*) exit 0 ;;
esac
if printf '%s' "$cmd" | grep -Eq '(exec_cmd|dispatch[[:space:]]+exec|movetoworkspace|"?workspace"?[[:space:]]*=).*special:'; then
    echo "Blocked: don't start windows on a hidden (special:) workspace by hand; they get left running and fill the GPU. Use \`make hidden-play SECS=N GAME=ID PLAY_ARGS=...\` (a fixed time, waits for the window to close), render with the CLI, or ask the user. \`make windows\` lists player windows; \`make windows-close\` closes hidden ones." >&2
    exit 2
fi
exit 0
