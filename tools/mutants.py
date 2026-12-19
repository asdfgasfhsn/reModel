#!/usr/bin/env python3
"""`make mutants`: the link code's named mutants (tools/mutants.json), each one a small change to
the source that a test must catch.

  mutants.py [--list] [ID...]    run every mutant (or those whose id starts with one of IDs)

Each mutant replaces `old` (which must occur once) by `new` in `file`, then:
  1. builds the tests (`cargo test --no-run ARGS`, not capped: compiling is bounded); a mutant that
     does not build counts as neither killed nor survived (UNVIABLE);
  2. runs them as `MEMCAP=4G tools/capped timeout 300 cargo test ARGS` (cargo does not rebuild, so
     the cap bounds the tests only: a broken copy of the code can loop for ever or allocate
     without end, and twice took the machine down uncapped). Killed by the cap or the timeout
     counts as killed.
A `cmd` that is not `cargo test ...` (the judges' selftest) is run as is, capped the same way.
The file is restored after each mutant (also on Ctrl-C); its original is kept in
out/scratch/mutants/ while a mutant is applied, and a copy left there by a run that was killed
is refused until put back. One mutant at a time. Exit 1 if any mutant survived or did not
apply (the code moved: update the list).

Named must-kills of the link review (its section 4): D1b, D2, D4, S2, P7, P29, P33 (the P ones
now in linknet::NetPacer). Not part of `make check`: about ten minutes.
"""
import json
import os
import shutil
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
LIST = os.path.join(ROOT, "tools", "mutants.json")
KEEP = os.path.join(ROOT, "out", "scratch", "mutants")
MEMCAP = os.environ.get("MUTANT_MEMCAP", "4G")
TIMEOUT = os.environ.get("MUTANT_TIMEOUT", "300")


def run_one(m, env):
    path = os.path.join(ROOT, m["file"])
    src = open(path).read()
    if src.count(m["old"]) != 1:
        return f"NOT-APPLIED ({src.count(m['old'])} matches of `old`)", []
    os.makedirs(KEEP, exist_ok=True)
    keep = os.path.join(KEEP, m["file"].replace("/", "__"))
    if os.path.exists(keep):
        sys.exit(f"mutants: {keep} is left from a run that was stopped: put it back over {m['file']} (or delete it) first")
    shutil.copy2(path, keep)
    try:
        open(path, "w").write(src.replace(m["old"], m["new"]))
        cmd = m["cmd"].split()
        if cmd[:2] == ["cargo", "test"]:
            cargo = env.get("CARGO", "cargo").split()
            build = subprocess.run(cargo + ["test", "--no-run"] + cmd[2:], cwd=ROOT, env=env, capture_output=True, text=True)
            if build.returncode != 0:
                return "UNVIABLE (does not build)", []
            cmd = cargo + cmd[1:]
        r = subprocess.run(["tools/capped", "timeout", TIMEOUT] + cmd, cwd=ROOT, env=dict(env, MEMCAP=MEMCAP),
                           capture_output=True, text=True)
        out = r.stdout + r.stderr
        failed = [line.split()[1] for line in out.splitlines() if line.startswith("test ") and line.endswith("FAILED")]
        if r.returncode == 0:
            return "SURVIVED", []
        if r.returncode in (124, 137, -9):
            return f"killed (cap or timeout, exit {r.returncode})", failed
        return "killed", failed
    finally:
        shutil.copy2(keep, path)
        os.utime(path)  # newer than the mutant's build, so cargo rebuilds the real source
        os.remove(keep)


def main(args):
    muts = json.load(open(LIST))
    if args[:1] == ["--list"]:
        for m in muts:
            print(f"{m['id']:40} {m['file']}: {m['cmd']}")
        return 0
    if args[:1] in (["-h"], ["--help"]):
        print(__doc__)
        return 0
    pick = [m for m in muts if not args or any(m["id"].startswith(a) for a in args)]
    if not pick:
        sys.exit(f"mutants: none of {args} in {LIST}")
    env = dict(os.environ)
    bad, killed, unviable = [], 0, 0
    for m in pick:
        res, failed = run_one(m, env)
        print(f"{m['id']:40} {res}{'  ' + ', '.join(failed[:3]) if failed else ''}", flush=True)
        if res.startswith("killed"):
            killed += 1
        elif res.startswith("UNVIABLE"):
            unviable += 1
        else:
            bad.append(m["id"])
    print(f"mutants: {killed} of {len(pick)} killed, {unviable} did not build" + (f"; not killed: {', '.join(bad)}" if bad else ""))
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
