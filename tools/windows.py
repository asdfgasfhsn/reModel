#!/usr/bin/env python3
"""List reModel player windows, and close the hidden ones.

    tools/windows.py            list every player window: workspace, age,
                                GPU memory
    tools/windows.py --close    close the players on hidden (special)
                                workspaces; --all closes visible ones too

Hyprland only. A hidden player holds about 300 MiB of GPU memory and keeps
running out of sight; forgotten ones fill the card. Agents start hidden
players only through tools/hidden-play, which cannot leave one behind.
"""

import json
import os
import shutil
import subprocess
import sys
import time


def run(*cmd):
    return subprocess.run(cmd, capture_output=True, text=True, check=False).stdout


def gpu_memory():
    if not shutil.which("nvidia-smi"):
        return {}
    out = run("nvidia-smi", "--query-compute-apps=pid,used_memory", "--format=csv,noheader,nounits")
    mem = {}
    for line in out.splitlines():
        parts = [p.strip() for p in line.split(",")]
        if len(parts) == 2 and parts[0].isdigit() and parts[1].isdigit():
            mem[int(parts[0])] = int(parts[1])
    return mem


def age(pid):
    try:
        ticks = int(open(f"/proc/{pid}/stat").read().rsplit(")", 1)[1].split()[19])
        uptime = float(open("/proc/uptime").read().split()[0])
        return uptime - ticks / os.sysconf("SC_CLK_TCK")
    except (OSError, ValueError, IndexError):
        return None


def players():
    try:
        clients = json.loads(run("hyprctl", "clients", "-j") or "[]")
    except json.JSONDecodeError:
        return []
    found = []
    for c in clients:
        try:
            comm = open(f"/proc/{c['pid']}/comm").read().strip()
        except OSError:
            continue
        if comm == "remodel-play":
            found.append(c)
    return found


def main():
    args = sys.argv[1:]
    close = "--close" in args
    everywhere = "--all" in args
    if not os.environ.get("HYPRLAND_INSTANCE_SIGNATURE") or not shutil.which("hyprctl"):
        print("windows: needs Hyprland", file=sys.stderr)
        return 2
    mem = gpu_memory()
    wins = players()
    if not wins:
        print("no reModel windows")
        return 0
    closed = []
    for c in wins:
        ws = c["workspace"]["name"]
        hidden = ws.startswith("special:")
        pid = c["pid"]
        a = age(pid)
        when = f"{a / 60:.0f} min" if a is not None else "?"
        used = f"{mem[pid]} MiB" if pid in mem else "-"
        shown = "hidden" if hidden else "shown"
        line = f"{pid:>8}  {ws:<24} {shown:<6}  {when:>7}  {used:>9}  {c['title'][:60]}"
        if close and (hidden or everywhere):
            run("hyprctl", "dispatch", f'function() hl.dispatch(hl.dsp.window.close({{ window = "address:{c["address"]}" }})) end')
            closed.append(c["pid"])
            line += "  (closed)"
        print(line)
    if close:
        for _ in range(30):
            if not any(os.path.exists(f"/proc/{p}") for p in closed):
                break
            time.sleep(0.1)
        left = [p for p in closed if os.path.exists(f"/proc/{p}")]
        print(f"closed {len(closed)}" + (f"; still quitting: {' '.join(map(str, left))}" if left else ""))
    return 0


if __name__ == "__main__":
    sys.exit(main())
