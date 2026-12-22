#!/usr/bin/env python3
"""tools/capped on macOS: run a command, and kill it and what it started when
their memory together passes the cap (macOS has no limit the kernel keeps).

  tools/capped-mac.py CAP COMMAND [ARGS..]     CAP: 8G, 512M, 4096K or bytes

The memory is each process's physical footprint, the number Activity Monitor
shows, looked at ten times a second: a run can go past the cap by what it
takes in that time. Exit code: the command's own; 128 + the signal when one
ended it, so 137 for one stopped at the cap, as under systemd.
"""
import ctypes
import os
import signal
import subprocess
import sys
import threading

EVERY = 0.1
libc = ctypes.CDLL(None, use_errno=True)


def size(s):
    unit = {"K": 1 << 10, "M": 1 << 20, "G": 1 << 30, "T": 1 << 40}.get(s[-1:].upper())
    return int(float(s[:-1]) * unit) if unit else int(s)


def footprint(pid):
    """ri_phys_footprint of rusage_info_v0 (<sys/resource.h>): a 16-byte uuid,
    then 64-bit counters, the footprint the eighth. 0 for a process gone."""
    buf = (ctypes.c_uint64 * 32)()
    return buf[2 + 7] if libc.proc_pid_rusage(pid, 0, ctypes.byref(buf)) == 0 else 0


def tree(pid):
    out, todo = [], [pid]
    while todo:
        p = todo.pop()
        out.append(p)
        kids = (ctypes.c_int * 1024)()
        n = libc.proc_listchildpids(p, kids, ctypes.sizeof(kids))
        todo += [k for k in kids[:max(0, min(n, 1024))] if k > 0 and k not in out]
    return out


def main():
    cap, cmd = size(sys.argv[1]), sys.argv[2:]
    try:
        p = subprocess.Popen(cmd)
    except OSError as e:
        print(f"capped: {cmd[0]}: {e.strerror}", file=sys.stderr)
        return 127 if isinstance(e, FileNotFoundError) else 126
    for s in (signal.SIGTERM, signal.SIGHUP):
        signal.signal(s, lambda sig, _: p.send_signal(sig))
    # (The terminal sends these to the command as well.)
    for s in (signal.SIGINT, signal.SIGQUIT):
        signal.signal(s, lambda *_: None)
    over = threading.Event()

    def watch():
        while p.returncode is None and not over.wait(EVERY):
            pids = tree(p.pid)
            used = sum(map(footprint, pids))
            if used > cap and p.returncode is None:
                print(f"capped: stopped at {used >> 20} MiB, over the cap of {cap >> 20} MiB (MEMCAP): {' '.join(cmd)[:200]}",
                      file=sys.stderr, flush=True)
                for q in pids:
                    try:
                        os.kill(q, signal.SIGKILL)
                    except OSError:
                        pass
                return

    threading.Thread(target=watch, daemon=True).start()
    rc = p.wait()
    over.set()
    return 128 - rc if rc < 0 else rc


if __name__ == "__main__":
    sys.exit(main())
