#!/usr/bin/env python3
"""Analysis half of `make link-boot-matrix` (tools/link-boot-matrix.sh).

  link-boot-matrix.py case CASE_DIR     read CASE_DIR/p*.log and meta.txt, write CASE_DIR/result.json
                                        and print one summary line
  link-boot-matrix.py report OUT_DIR    read OUT_DIR/*/*/result.json, write OUT_DIR/boot-matrix-report.md
                                        and exit 1 if any case failed

A player's `--perf-log` prints a `net` line a second (frame, delay, held share, underruns,
boundaries, holds), a `late` line a second (the lateness rule in shadow: the D in force, the D
the rule would have set, its target and the pairs' half-sums; docs/hw/link-board.md 12.10), the
link hub's "link ready" line, the verdict when it changes and the drop lines; this reads those. It reads logs only: no ROM data, no emulator state.
"""
import json
import os
import re
import sys

ARCADE_FPS = 57.52
SKIP_S = 5.0  # speed is judged from this many seconds after frame 0
WINDOW_S = 5.0
PASS_AVG = 95.0
PASS_MIN_WINDOW = 85.0
LATE_LAG_S = 5.0  # the present delay rule's reaction time, for the look-ahead reading of the shadow criterion

NET = re.compile(
    r"^\[\s*([\d.]+)s\] net\s+frame (\d+) D (\d+) held ([\d.]+)% lead ([+-][\d.]+) rtt (\S+) p95 (\S+) "
    r"queued_ms (\d+) audio_step ([\d.]+) underruns (\d+) boundaries (\d+) held (\d+) held_ms (\d+)"
)
READY = re.compile(r"link\s+frame (\d+): link ready")
VERDICT = re.compile(r"^\[\s*([\d.]+)s\] net verdict\s+(.*)$")
LATE = re.compile(r"^\[\s*([\d.]+)s\] late\s+D (\d+) shadow (\S+) target (\S+) pairs (.*) offset (.*)$")
DELAY = re.compile(r"^\[\s*([\d.]+)s\] delay\s+(.*)$")
DROP = re.compile(r"net link play: (P\d+) dropped at frame (\d+)")
LEFT = re.compile(r"net link play: (P\d+) left")


def meta(case):
    m = {}
    try:
        for line in open(os.path.join(case, "meta.txt")):
            k, _, v = line.strip().partition("=")
            m[k] = v
    except OSError:
        pass
    return m


def player(path, scenario):
    """Everything measured from one player's log."""
    r = {"log": os.path.basename(path), "net": [], "late": [], "verdicts": [], "delays": [], "drops": [], "left": []}
    ready = None
    for line in open(path, errors="replace"):
        line = line.rstrip("\n")
        m = NET.match(line)
        if m:
            t, f, d, held, lead, rtt, p95, q, step, under, bnd, h, hms = m.groups()
            p95v = float(p95) if re.fullmatch(r"[\d.]+", p95) else None
            r["net"].append((float(t), int(f), int(d), float(held), int(under), int(bnd), int(h), int(hms), p95v))
            continue
        m = LATE.match(line)
        if m:
            t, d, sd, tg, pairs, _off = m.groups()
            num = lambda x: int(x) if x.isdigit() else None
            halves = [float(x) for x in re.findall(r"P\d+-P\d+ ([\d.-]+)", pairs)]
            r["late"].append((float(t), int(d), num(sd), num(tg), max(halves, default=None)))
            continue
        m = READY.search(line)
        if m and ready is None:
            ready = int(m.group(1))
            continue
        m = VERDICT.match(line)
        if m:
            r["verdicts"].append((float(m.group(1)), m.group(2)))
            continue
        m = DELAY.match(line)
        if m:
            r["delays"].append((float(m.group(1)), m.group(2)))
            continue
        m = DROP.search(line)
        if m:
            r["drops"].append((m.group(1), int(m.group(2))))
            continue
        m = LEFT.search(line)
        if m:
            r["left"].append(m.group(1))
    r["ready_frame"] = ready
    net = r["net"]
    if not net:
        return r
    t1, f1 = net[0][0], net[0][1]
    t0 = t1 - f1 / ARCADE_FPS  # when frame 0 was made (the lockstep's start)
    r["t0"] = t0
    r["last_frame"] = net[-1][1]
    if ready is not None:
        # the first net line at or after the ready frame, interpolated back to the frame itself
        for (t, f, *_rest) in net:
            if f >= ready:
                r["ready_s"] = t - (f - ready) / ARCADE_FPS - t0
                break
    pts = [p for p in net if p[0] >= t0 + SKIP_S]
    if len(pts) >= 2:
        a, b = pts[0], pts[-1]
        r["avg_speed"] = (b[1] - a[1]) / (b[0] - a[0]) / ARCADE_FPS * 100
        wins = []
        i = 0
        while i < len(pts):
            j = i + 1
            while j < len(pts) and pts[j][0] - pts[i][0] < WINDOW_S:
                j += 1
            if j >= len(pts):
                break
            wins.append((pts[i][0] - t0, (pts[j][1] - pts[i][1]) / (pts[j][0] - pts[i][0]) / ARCADE_FPS * 100))
            i = j
        r["windows"] = wins
        r["min_window"] = min((w[1] for w in wins), default=None)
        dn = b[5] - a[5]
        r["held_pct"] = (b[6] - a[6]) / dn * 100 if dn else 0.0
        r["held_ms"] = b[7] - a[7]
        r["max_panel_held"] = max(p[3] for p in pts)
        r["underruns"] = b[4] - a[4]
        r["underruns_total"] = net[-1][4]
        r["delay_end"] = net[-1][2]
        r["delay_max"] = max(p[2] for p in net)
        r["delay_start"] = net[0][2]
        # The round trip's 95th percentile (ms) as the panel had it, median over the run from 5 s on.
        p95s = sorted(p[8] for p in pts if p[8] is not None)
        r["p95_ms"] = p95s[len(p95s) // 2] if p95s else None
    # The lateness rule in shadow against the D in force (the link review's shadow criterion:
    # its target never more than 1 over the present rule's D). Reported under two readings and
    # not judged: which one is the criterion is the owner's to decide (docs/hw/link-board.md
    # 12.10). Strict: against the D in force that very second. Look-ahead: against the most D
    # the present rule reaches within LATE_LAG_S (it decides on 4 s windows, the lateness at once).
    late = r["late"]
    r["target_max"] = max((x[3] for x in late if x[3] is not None), default=None)
    r["shadow_max"] = max((x[2] for x in late if x[2] is not None), default=None)
    r["half_max"] = max((x[4] for x in late if x[4] is not None), default=None)
    # The first half-sum measured (s from frame 0, frames): how near a clean link came to
    # reading as one that needs more D.
    first = next((x for x in late if x[4] is not None), None)
    r["half_first"] = first and (round(first[0] - t0, 1), first[4])
    r["target_over_now"] = [(x[0] - t0, x[3], x[1]) for x in late if x[3] is not None and x[3] > x[1] + 1]
    r["target_over"] = []
    for x in late:
        if x[3] is None:
            continue
        d_soon = max(y[1] for y in late if x[0] <= y[0] <= x[0] + LATE_LAG_S)
        if x[3] > d_soon + 1:
            r["target_over"].append((x[0] - t0, x[3], d_soon))
    return r


def judge(case, m):
    """Pass/fail and the notes, from the players' measurements."""
    scen = m.get("scenario", "")
    players = [player(os.path.join(case, f), scen) for f in sorted(os.listdir(case)) if re.fullmatch(r"p\d+\.log", f)]
    nodes = int(m.get("nodes", len(players)))
    faulty = scen.startswith("e")
    fails, notes = [], []
    res = {"scenario": scen, "game": m.get("game"), "nodes": nodes, "players": [], "fails": fails, "notes": notes}
    if len(players) < nodes:
        fails.append(f"only {len(players)} of {nodes} players started")
    for i, p in enumerate(players):
        name = "host" if i == 0 else f"join{i}"
        if p["ready_frame"] is None:
            fails.append(f"{name}: link ready never reached ({p['last_frame'] if p.get('last_frame') else 'no'} frames made)")
        if m.get(f"early_exit_p{i}"):
            fails.append(f"{name}: exited before the harness stopped it ({m[f'early_exit_p{i}']})")
        if "avg_speed" not in p:
            fails.append(f"{name}: no speed measured (too few net lines)")
        else:
            if p["avg_speed"] < PASS_AVG:
                fails.append(f"{name}: average speed {p['avg_speed']:.0f}% from {SKIP_S:.0f} s on (want {PASS_AVG:.0f}%)")
            if p["min_window"] is not None and p["min_window"] < PASS_MIN_WINDOW:
                fails.append(f"{name}: a 5 s window at {p['min_window']:.0f}% (want {PASS_MIN_WINDOW:.0f}%)")
        # A slow-redraw or slow-frame joiner (d, d5, d8, db): its frames run on the pacer's timer,
        # so D does not move for it (rc7 went 2 to 3 for d).
        if scen.startswith("d") and p.get("delay_max") is not None and p["delay_max"] > p["delay_start"]:
            fails.append(f"{name}: D rose from {p['delay_start']} to {p['delay_max']} for a slow-redraw joiner")
        # The shadow criterion: reported, not judged (the owner decides its reading).
        if p.get("target_over_now"):
            t, tg, d = p["target_over_now"][0]
            soon = p.get("target_over") or []
            notes.append(
                f"{name}: shadow criterion (not judged): the lateness rule's target {tg} over the D {d} in force + 1 "
                f"at {t:.0f} s, {len(p['target_over_now'])} s in all (strict reading); over the most D the present "
                f"rule reached within {LATE_LAG_S:.0f} s + 1 for {len(soon)} s"
                + (f" (first {soon[0][1]} against {soon[0][2]} at {soon[0][0]:.0f} s)" if soon else "")
                + " (look-ahead reading)"
            )
        # drops: only those well before the end are unexpected (killing both players at the end
        # makes the first to go look like a drop to the other)
        for who, f in p["drops"]:
            if f < p.get("last_frame", 0) - 400:
                fails.append(f"{name}: {who} dropped at frame {f}, {p['last_frame'] - f} frames before the end")
        for t, v in p["verdicts"]:
            if v.startswith("Racing on alone"):
                if t < (p["net"][-1][0] - 3 if p["net"] else 0):
                    fails.append(f"{name}: 'Racing on alone' at {t:.0f} s, well before the end")
                continue
            fine = v.startswith("Network fine")
            # "X runs ahead (held 15%): check its pacing. Network fine." says the link is fine: a note
            if not fine and v.rstrip().endswith("Network fine."):
                notes.append(f"{name}: verdict at {t:.0f} s: {v}")
                continue
            low = p.get("min_window")
            # misleading only if a window in the 10 s before the verdict ran slow
            recent = [w for (ws, w) in p.get("windows", []) if t - p["t0"] - 10 <= ws <= t - p["t0"]]
            if fine and recent and min(recent) < PASS_MIN_WINDOW:
                fails.append(f"{name}: verdict 'Network fine' at {t:.0f} s but a window just before ran at {min(recent):.0f}% (misleading)")
            if not fine and not faulty:
                notes.append(f"{name}: verdict at {t:.0f} s in a clean scenario: {v}")
                fails.append(f"{name}: unexpected verdict in a clean scenario: {v}")
            if not fine and faulty:
                notes.append(f"{name}: verdict at {t:.0f} s: {v}")
        res["players"].append(
            {
                "name": name,
                "ready_frame": p["ready_frame"],
                "ready_s": p.get("ready_s"),
                "avg_speed": p.get("avg_speed"),
                "min_window": p.get("min_window"),
                "held_pct": p.get("held_pct"),
                "max_panel_held": p.get("max_panel_held"),
                "underruns": p.get("underruns"),
                "underruns_total": p.get("underruns_total"),
                "delay_end": p.get("delay_end"),
                "delay_max": p.get("delay_max"),
                "p95_ms": p.get("p95_ms"),
                "delay_changes": len(p["delays"]),
                "target_max": p.get("target_max"),
                "shadow_max": p.get("shadow_max"),
                "half_max": p.get("half_max"),
                "half_first": p.get("half_first"),
                "over_strict_s": len(p.get("target_over_now") or []),
                "over_lag_s": len(p.get("target_over") or []),
                "verdicts": [f"{t:.0f}s {v}" for t, v in p["verdicts"]],
                "drops": p["drops"],
                "windows": [(round(a, 1), round(b)) for a, b in p.get("windows", [])],
            }
        )
    frames = [p["ready_frame"] for p in players if p["ready_frame"] is not None]
    if len(set(frames)) > 1:
        notes.append(f"players saw link ready at different frames: {frames}")
    res["ready_frame"] = frames[0] if frames else None
    res["pass"] = not fails
    return res


def case_cmd(case):
    m = meta(case)
    res = judge(case, m)
    json.dump(res, open(os.path.join(case, "result.json"), "w"), indent=1)
    ps = res["players"]
    worst = min((p["avg_speed"] for p in ps if p["avg_speed"] is not None), default=None)
    low = min((p["min_window"] for p in ps if p["min_window"] is not None), default=None)
    print(
        f"{res['game']:9} {res['scenario']:4} {'PASS' if res['pass'] else 'FAIL'} ready {res['ready_frame']} "
        f"avg {worst if worst is None else round(worst)}% min5s {low if low is None else round(low)}%"
        + ("".join(f"\n    - {f}" for f in res["fails"]))
    )
    return 0


def cell(res):
    if res is None:
        return "-"
    ps = res["players"]
    avgs = [p["avg_speed"] for p in ps if p["avg_speed"] is not None]
    lows = [p["min_window"] for p in ps if p["min_window"] is not None]
    if not avgs:
        return "FAIL no speed" if not res["pass"] else "?"
    s = f"{'ok' if res['pass'] else 'FAIL'} r{res['ready_frame'] if res['ready_frame'] is not None else '?'} {min(avgs):.0f}/{min(lows) if lows else 0:.0f}"
    return s


def report_cmd(out):
    games, cases = [], {}
    for g in sorted(os.listdir(out)):
        gd = os.path.join(out, g)
        if not os.path.isdir(gd):
            continue
        for s in sorted(os.listdir(gd)):
            rj = os.path.join(gd, s, "result.json")
            if os.path.exists(rj):
                cases[(g, s)] = json.load(open(rj))
                if g not in games:
                    games.append(g)
    scens = sorted({s for _, s in cases}, key=lambda s: (s[0], s))
    L = ["# Link boot matrix", ""]
    L += [
        "Real `remodel-play` players over loopback, each on a private headless sway. Cell: result, link ready frame",
        "(`r928`), then average speed % from 5 s after frame 0 / lowest 5 s window %. Pass: link ready in every player,",
        f"average >= {PASS_AVG:.0f}%, no window under {PASS_MIN_WINDOW:.0f}%, no unexpected drop, no clean-run verdict but Network fine. The lateness rule in shadow is reported, not judged: its criterion (target never over D + 1) awaits the owner's reading, so both are given, against the D in force (strict) and against the most D the present rule reaches within 5 s (look-ahead).",
        "Worst player of the case is shown. `-` = not run or skipped. State hashes: remodel-play prints none, so not compared.",
        "",
    ]
    L.append("| game | " + " | ".join(scens) + " |")
    L.append("|---|" + "---|" * len(scens))
    for g in games:
        L.append(f"| {g} | " + " | ".join(cell(cases.get((g, s))) for s in scens) + " |")
    # The host's round trip with a slow-redraw joiner against the clean run's: the joiner's
    # acknowledgements and pongs go out on the pacer's 2 ms pump, not on its redraws.
    nfail = 0
    for (g, s), r in sorted(cases.items()):
        clean = cases.get((g, "a"))
        if not s.startswith("d") or clean is None:
            continue
        mine, base = r["players"][0].get("p95_ms"), clean["players"][0].get("p95_ms")
        if mine is not None and base is not None:
            line = f"host round trip p95 {mine:.1f} ms against {base:.1f} ms clean"
            # (Judged for d only: a frame or a draw that holds the joiner's main thread N ms
            # delays its answers by up to N ms, as d5, d8 and db show; only a thread of the
            # network's own would change that.)
            if s == "d" and mine > base + 5:
                r["fails"].append(line + " (more than 5 ms over)")
                r["pass"] = False
            else:
                r["notes"].append(line)
    L += ["", "## Failures and notes", ""]
    for (g, s), r in sorted(cases.items()):
        if r["pass"] and not r["notes"]:
            continue
        L.append(f"### {g} {s} ({r['nodes']} nodes) {'PASS' if r['pass'] else 'FAIL'}")
        for f in r["fails"]:
            L.append(f"- FAIL {f}")
        for n in r["notes"]:
            L.append(f"- note {n}")
        for p in r["players"]:
            L.append(
                f"- {p['name']}: ready frame {p['ready_frame']} at {p['ready_s'] and round(p['ready_s'], 1)} s, "
                f"avg {p['avg_speed'] and round(p['avg_speed'])}%, min window {p['min_window'] and round(p['min_window'])}%, "
                f"held {p['held_pct'] and round(p['held_pct'], 1)}% (panel max {p['max_panel_held']}%), underruns {p['underruns']} "
                f"(total {p['underruns_total']}), D end {p['delay_end']} max {p['delay_max']}, {p['delay_changes']} delay lines, "
                f"lateness target max {p.get('target_max')} shadow D max {p.get('shadow_max')} half-sum max {p.get('half_max')} first {p.get('half_first')} "
                f"(s, frames), target over D + 1 for {p.get('over_strict_s')} s strict, {p.get('over_lag_s')} s look-ahead; "
                f"windows {p['windows']}"
            )
            for v in p["verdicts"]:
                L.append(f"    - verdict {v}")
        L.append("")
        nfail += not r["pass"]
    L += ["## Timing per case", "", "| game | scenario | player | ready s from frame 0 | frames/57.52 | avg % | min 5 s % | held % | underruns (after 5 s/total) | D end/max | shadow D max/target max (half-sum max, frames) | target over D + 1, s (strict/look-ahead) | p95 ms | verdicts |", "|---|---|---|---|---|---|---|---|---|---|---|---|---|---|"]
    for (g, s), r in sorted(cases.items()):
        for p in r["players"]:
            exp = p["ready_frame"] / ARCADE_FPS if p["ready_frame"] else None
            f = lambda x, n=1: "-" if x is None else f"{x:.{n}f}"
            L.append(
                f"| {g} | {s} | {p['name']} | {f(p['ready_s'])} | {f(exp)} | {f(p['avg_speed'], 0)} | {f(p['min_window'], 0)} | "
                f"{f(p['held_pct'])} | {p['underruns']}/{p['underruns_total']} | {p['delay_end']}/{p['delay_max']} | "
                f"{p.get('shadow_max') if p.get('shadow_max') is not None else '-'}/{p.get('target_max') if p.get('target_max') is not None else '-'} ({f(p.get('half_max'), 2)}) | {p.get('over_strict_s', '-')}/{p.get('over_lag_s', '-')} | {f(p.get('p95_ms'))} | "
                f"{'; '.join(p['verdicts']) or '-'} |"
            )
    open(os.path.join(out, "boot-matrix-report.md"), "w").write("\n".join(L) + "\n")
    total = len(cases)
    print(f"link-boot-matrix: {total - nfail} of {total} cases passed; report {os.path.join(out, 'boot-matrix-report.md')}")
    return 1 if nfail else 0


if __name__ == "__main__":
    if len(sys.argv) == 3 and sys.argv[1] == "case":
        sys.exit(case_cmd(sys.argv[2]))
    if len(sys.argv) == 3 and sys.argv[1] == "report":
        sys.exit(report_cmd(sys.argv[2]))
    sys.exit(__doc__)
