#!/usr/bin/env python3
"""Analysis half of `make link-boot-matrix` (tools/link-boot-matrix.sh).

  link-boot-matrix.py case CASE_DIR     read CASE_DIR/p*.log and meta.txt, write CASE_DIR/result.json
                                        and print one summary line
  link-boot-matrix.py report OUT_DIR [--scenarios "S..."] [GAME...]
                                        read OUT_DIR/*/*/result.json (only those games' and scenarios'
                                        when given: a run's own), write OUT_DIR/boot-matrix-report.md
                                        and exit 1 if any case failed
  link-boot-matrix.py selftest          the judges on made-up logs (`make link-judges-test`)
  link-boot-matrix.py race LOG...       a two-machine race's `--perf-log` files (the host's first): the
                                        acceptance numbers of out/scratch/acceptance-races.md, a line
                                        each and PASS or FAIL; exit 1 if any failed

Judges (docs/hw/link-board.md 12.10, the link review's section 4), from 5 s after frame 0 to the
frame the harness waits for (link ready + AFTER s; what comes after is the players being stopped):
every case: link ready, speed, no early drop, no misleading verdict. Clean (a b c f3 f4): D never
above the D the session started with, held share under 2%, no underrun. A slow joiner (d d5 d8
db): D never above the start, held share under 2%, underruns at most the clean run's + 1, and for
d the host's round trip p95 within 5 ms of the clean run's. Spikes (e: the sharp profile, es:
smooth): on the host, the lateness target never stays above D for 5 s, and a
raise goes no more than 1 above the largest target of the 5 s before it; on every player, D
within the profile's ceiling, no raise once the target is back at 2, and D back down after the
calm (at 2, timed by the change: sharp within 10 s of it, smooth within 60 s); a run that ends
sooner after the calm is noted "not judged" (e runs 30 s past link ready, es 80 s, for this). In e
the lobby's D is already sharp's ceiling (the faults run through the handshake), so the rise is
judged in es only.

A player's `--perf-log` prints a `net` line a second (frame, delay, held share, underruns,
boundaries, holds), a `late` line a second (what the delay rule reads: the D in force, the
target the pairs' lateness asks for, the delay profile and the half-sums; docs/hw/link-board.md 12.10), the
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
FOLLOW_S = 5.0  # D reaches the lateness target within this
HELD_MAX = 2.0  # held share, %, clean and slow-joiner cases
CALM_D = 2  # the least D (linknet::AUTO_MIN): where the spike cases come back to
# By profile: the ceiling, and how long after the target is back at CALM_D the D in force must
# be back at CALM_D, timed by the change (smooth: its 30 s calm, then the window; the simulator
# has it back 39 s after a spike's end, the real players about 31 s).
PROFILES = {"sharp": (5, 10.0), "smooth": (8, 60.0)}
CLEAN = ("a", "b", "c", "f3", "f4")

NET = re.compile(
    r"^\[\s*([\d.]+)s\] net\s+frame (\d+) D (\d+) held ([\d.]+)% lead ([+-][\d.]+) rtt (\S+) p95 (\S+) "
    r"queued_ms (\d+) audio_step ([\d.]+) underruns (\d+) boundaries (\d+) held (\d+) held_ms (\d+)"
    r"(?:.* stops (\d+) stopped_ms (\d+))?"
)
# A joiner's log names the host among its peers.
PEER_HOST = re.compile(r"netpeer\s+P\d+ host ")
READY = re.compile(r"link\s+frame (\d+): link ready")
VERDICT = re.compile(r"^\[\s*([\d.]+)s\] net verdict\s+(.*)$")
LATE = re.compile(r"^\[\s*([\d.]+)s\] late\s+D (\d+) target (\S+) profile (\S+) pairs (.*) offset (.*)$")
DELAY = re.compile(r"^\[\s*([\d.]+)s\] delay\s+(.*)$")
CHANGE = re.compile(r"^(\d+) -> (\d+) ")
ASKS = re.compile(r"the lateness asks for (\d+)")
DROP = re.compile(r"net link play: (P\d+) dropped at frame (\d+)")
LEFT = re.compile(r"net link play: (P\d+) left")
# A machine back from a pause (crates/play/src/main.rs): how long, and the frame it stopped at.
RESUME = re.compile(r"^\[\s*([\d.]+)s\] resume\s+paused ([\d.]+) s; clock reset \(epoch at frame (\d+)")


def meta(case):
    m = {}
    try:
        for line in open(os.path.join(case, "meta.txt")):
            k, _, v = line.strip().partition("=")
            m[k] = v
    except OSError:
        pass
    return m


def player(path, scenario, after=None, lines=None):
    """Everything measured from one player's log (`after`: the seconds past link ready the
    harness ran it for; what comes later is not judged; `lines`: the log's lines, not read
    from `path`, for the self-test)."""
    r = {"log": os.path.basename(path), "net": [], "late": [], "verdicts": [], "delays": [], "drops": [], "left": [], "pauses": [],
         "stops": [], "role": None}
    ready = None
    last_stops, last_frame = 0, 0
    for line in lines if lines is not None else open(path, errors="replace"):
        line = line.rstrip("\n")
        m = NET.match(line)
        if m:
            t, f, d, held, lead, rtt, p95, q, step, under, bnd, h, hms, nstops, _sms = m.groups()
            p95v = float(p95) if re.fullmatch(r"[\d.]+", p95) else None
            # This machine's stops (#54: its game ran nothing for 250 ms or more; the others
            # waited): the frames between the line before and this one, when the count rose.
            if nstops is not None:
                if int(nstops) > last_stops:
                    r["stops"].append((last_frame, int(f)))
                last_stops = int(nstops)
            last_frame = int(f)
            r["net"].append((float(t), int(f), int(d), float(held), int(under), int(bnd), int(h), int(hms), p95v))
            continue
        m = LATE.match(line)
        if m:
            t, d, tg, prof, pairs, _off = m.groups()
            num = lambda x: int(x) if x.isdigit() else None
            halves = [float(x) for x in re.findall(r"P\d+-P\d+ ([\d.-]+)", pairs)]
            r["late"].append((float(t), int(d), prof, num(tg), max(halves, default=None)))
            continue
        m = RESUME.match(line)
        if m:
            # At frame 0 it is the wait before the lockstep's start (the lobby), not a pause.
            if int(m.group(3)) > 0:
                r["pauses"].append((float(m.group(1)), float(m.group(2)), int(m.group(3))))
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
            continue
        if PEER_HOST.search(line):
            r["role"] = "joiner"
        elif r["role"] is None and " netpeer " in line:
            r["role"] = "host"
    r["ready_frame"] = ready
    net = r["net"]
    if not net:
        return r
    t1, f1 = net[0][0], net[0][1]
    t0 = t1 - f1 / ARCADE_FPS  # when frame 0 was made (the lockstep's start)
    r["t0"] = t0
    r["last_frame"] = net[-1][1]
    # The frame the harness waited for: the players are stopped some time after it, and the
    # first to stop holds the others (an underrun, a hold), which is not the link's.
    stop = ready + after * ARCADE_FPS if ready is not None and after else None
    r["stop_frame"] = stop
    if ready is not None:
        # the first net line at or after the ready frame, interpolated back to the frame itself
        for (t, f, *_rest) in net:
            if f >= ready:
                r["ready_s"] = t - (f - ready) / ARCADE_FPS - t0
                break
    pts = [p for p in net if p[0] >= t0 + SKIP_S and (stop is None or p[1] <= stop)]
    r["t_end"] = pts[-1][0] if pts else None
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
        # D over the judged run: from the first net line (the lobby's D) to the frame the harness
        # waits for (as the speed is; the stopping players can hold each other after it).
        judged = [p for p in net if stop is None or p[1] <= stop]
        r["delay_end"] = judged[-1][2]
        r["delay_max"] = max(p[2] for p in judged)
        r["delay_start"] = judged[0][2]
        # The round trip's 95th percentile (ms) as the panel had it, median over the run from 5 s on.
        p95s = sorted(p[8] for p in pts if p[8] is not None)
        r["p95_ms"] = p95s[len(p95s) // 2] if p95s else None
    # The lateness target against the D in force: D follows it up (the target is already
    # within the profile's ceiling), so a target that stays above the D in force for FOLLOW_S
    # (every `late` line from it on, a second apart) is a rise not made. A target that drops
    # back sooner is not: one change at a time, at most one a `raise_every` (smooth: 1 s), so a
    # target that rises again right after a raise can sit a second above D and go back down.
    t_end = r.get("t_end")
    late = [x for x in r["late"] if t_end is None or x[0] <= t_end]
    r["late"] = late
    r["target_max"] = max((x[3] for x in late if x[3] is not None), default=None)
    r["profile"] = late[-1][2] if late else None
    r["half_max"] = max((x[4] for x in late if x[4] is not None), default=None)
    # The first half-sum measured (s from frame 0, frames): how near a clean link came to
    # reading as one that needs more D.
    first = next((x for x in late if x[4] is not None), None)
    r["half_first"] = first and (round(first[0] - t0, 1), first[4])
    r["unmet"] = []
    above = lambda y: y[3] is not None and y[3] > y[1]
    for x in late:
        if not above(x) or (late[-1][0] - x[0]) < FOLLOW_S:
            continue
        span = [y for y in late if x[0] <= y[0] <= x[0] + FOLLOW_S]
        if all(above(y) for y in span):
            r["unmet"].append((x[0] - t0, x[3], max(y[1] for y in span)))
    # The changes of D this player saw, (s, old, new), within the judged run.
    r["changes"] = []
    asked = {}
    for t, text in r["delays"]:
        m = CHANGE.match(text)
        if m and (t_end is None or t <= t_end):
            r["changes"].append((t, int(m.group(1)), int(m.group(2))))
            a = ASKS.search(text)
            if a:
                asked[t] = int(a.group(1))
    # A raise above the target, + 1: what the lateness asked for when this machine saw the
    # change (its `delay` line), or the largest target of the `late` lines of the FOLLOW_S
    # before it (once a second: the target can move between them).
    r["overshoot"] = []
    for t, old, new in r["changes"]:
        if new > old:
            seen = [x[3] for x in late if x[3] is not None and t - FOLLOW_S <= x[0] <= t]
            seen += [asked[t]] if t in asked else []
            if seen and new > max(seen) + 1:
                r["overshoot"].append((t - t0, old, new, max(seen)))
    # The calm: from the last second the target was above CALM_D.
    hot = [x[0] for x in late if x[3] is not None and x[3] > CALM_D]
    r["calm_from"] = hot[-1] if hot else None
    # The first change of D to CALM_D after the calm began (the back-down's time).
    r["back_at"] = next((t for t, a, b in r["changes"] if b == CALM_D and b < a and r["calm_from"] is not None and t >= r["calm_from"]), None)
    return r


def judge_link(scen, profile, i, p):
    """The link's own judges for one player (see the module's notes): the failures and the
    notes, in words."""
    out, notes = [], []
    if p.get("delay_max") is None:
        return out, notes
    held, under = p.get("held_pct"), p.get("underruns")
    if scen in CLEAN or scen.startswith("d"):
        why = "a clean link" if scen in CLEAN else "a slow joiner"
        if p["delay_max"] > p["delay_start"]:
            out.append(f"D rose from {p['delay_start']} to {p['delay_max']} on {why}")
        if held is not None and held >= HELD_MAX:
            out.append(f"held {held:.1f}% of boundaries on {why} (want under {HELD_MAX:.0f}%)")
    if scen in CLEAN and under:
        out.append(f"{under} underruns on a clean link (want none)")
    if not scen.startswith("e"):
        return out, notes
    ceiling, back_s = PROFILES.get(profile, PROFILES["sharp"])
    if p["delay_max"] > ceiling:
        out.append(f"D reached {p['delay_max']}, over the {profile} profile's ceiling {ceiling}")
    if i == 0:
        # The host decides: it follows the target up, and no further.
        for t, tg, d in p.get("unmet", [])[:1]:
            out.append(f"the lateness target {tg} at {t:.0f} s, but D only {d} within {FOLLOW_S:.0f} s ({len(p['unmet'])} s in all)")
        for t, old, new, tg in p.get("overshoot", [])[:1]:
            out.append(f"D raised {old} -> {new} at {t:.0f} s, over the lateness target ({tg}, the most it was in the {FOLLOW_S:.0f} s before) + 1")
    calm = p.get("calm_from")
    if calm is None:
        return out, notes
    t0, end = p["t0"], p.get("t_end")
    late_raise = [(t, a, b) for t, a, b in p.get("changes", []) if b > a and t > calm + 1]
    if late_raise:
        t, a, b = late_raise[0]
        out.append(f"D raised {a} -> {b} at {t - t0:.0f} s, after the target was back at {CALM_D} ({calm - t0:.0f} s)")
    d_calm = max([x[1] for x in p["late"] if abs(x[0] - calm) <= 1.1] or [CALM_D])
    if d_calm <= CALM_D:
        return out, notes
    ran = None if end is None else end - calm
    # The time D reached CALM_D after the calm, not the D at the end.
    back = p.get("back_at")
    if back is not None:
        if back - calm > back_s:
            out.append(f"D back at {CALM_D} {back - calm:.1f} s after the target was back at {CALM_D} ({calm - t0:.0f} s; want within {back_s:.0f} s)")
    elif ran is None or ran < back_s:
        notes.append(f"D back at {CALM_D} not judged: the run ends {ran or 0:.0f} s after the target was back at {CALM_D} (want {back_s:.0f} s)")
    else:
        out.append(f"D {p['delay_end']} at the end, not back at {CALM_D} within {back_s:.0f} s of the target back at {CALM_D} ({calm - t0:.0f} s)")
    return out, notes


def judge(case, m, players=None):
    """Pass/fail and the notes, from the players' measurements (`players`: already measured,
    for the self-test; else read from CASE's p*.log)."""
    scen = m.get("scenario", "")
    after = float(m["after"]) if m.get("after") else None
    if players is None:
        players = [player(os.path.join(case, f), scen, after) for f in sorted(os.listdir(case)) if re.fullmatch(r"p\d+\.log", f)]
    nodes = int(m.get("nodes", len(players)))
    faulty = scen.startswith("e")
    profile = m.get("profile") or "sharp"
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
        jf, jn = judge_link(scen, profile, i, p)
        fails.extend(f"{name}: {f}" for f in jf)
        notes.extend(f"{name}: {n}" for n in jn)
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
                "profile": p.get("profile"),
                "half_max": p.get("half_max"),
                "half_first": p.get("half_first"),
                "unmet_s": len(p.get("unmet") or []),
                "changes": [(round(t - p["t0"], 1), a, b) for t, a, b in p.get("changes", [])],
                "back_s": round(p["back_at"] - p["calm_from"], 1) if p.get("back_at") is not None else None,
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


def cross_judge(cases):
    """The judges of a slow joiner (d d5 d8 db) against the clean run (a) of the same game, `cases`
    by (game, scenario) as `judge` gave them: a failure goes into the case's fails."""
    for (g, s), r in sorted(cases.items()):
        clean = cases.get((g, "a"))
        if not s.startswith("d") or clean is None:
            continue
        # Underruns: a slow joiner's machines at most the clean run's + 1 (player by player).
        for p, c in zip(r["players"], clean["players"]):
            if p.get("underruns") is not None and c.get("underruns") is not None and p["underruns"] > c["underruns"] + 1:
                r["fails"].append(f"{p['name']}: {p['underruns']} underruns against {c['underruns']} in the clean run (want at most 1 more)")
                r["pass"] = False
        # The host's round trip with a slow-redraw joiner against the clean run's: the joiner's
        # acknowledgements and pongs go out on the pacer's 2 ms pump, not on its redraws.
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


def load_cases(out, only_games=(), only_scens=()):
    """The cases in `out` ((game, scenario): result) and their games: those of `only_games` and
    `only_scens` when given (a run's own; the cases of an earlier run of other games or
    scenarios stay in the folder), else all."""
    games, cases = [], {}
    for g in sorted(os.listdir(out)):
        gd = os.path.join(out, g)
        if not os.path.isdir(gd) or only_games and g not in only_games:
            continue
        for s in sorted(os.listdir(gd)):
            rj = os.path.join(gd, s, "result.json")
            if os.path.exists(rj) and (not only_scens or s in only_scens):
                cases[(g, s)] = json.load(open(rj))
                if g not in games:
                    games.append(g)
    return games, cases


def report_cmd(out, only_games=(), only_scens=()):
    games, cases = load_cases(out, only_games, only_scens)
    scens = sorted({s for _, s in cases}, key=lambda s: (s[0], s))
    L = ["# Link boot matrix", ""]
    L += [
        "Real `remodel-play` players over loopback, each on a private headless sway. Cell: result, link ready frame",
        "(`r928`), then average speed % from 5 s after frame 0 / lowest 5 s window %. Pass: link ready in every player,",
        f"average >= {PASS_AVG:.0f}%, no window under {PASS_MIN_WINDOW:.0f}%, no unexpected drop, no clean-run verdict but Network fine; "
        f"clean and slow-joiner cases: D never above its start, held under {HELD_MAX:.0f}%, no underrun clean (a slow joiner: the clean run's + 1); "
        f"spikes (e sharp, es smooth): the lateness target never above D for {FOLLOW_S:.0f} s, no raise more than 1 over it, within the profile's ceiling, "
        "no raise after the calm, and back at 2 after it (sharp within 10 s, smooth within 60 s). Judged from 5 s after frame 0 to the frame the harness waits for.",
        "Worst player of the case is shown. `-` = not run or skipped. State hashes: remodel-play prints none, so not compared.",
        "",
    ]
    cross_judge(cases)
    L.append("| game | " + " | ".join(scens) + " |")
    L.append("|---|" + "---|" * len(scens))
    for g in games:
        L.append(f"| {g} | " + " | ".join(cell(cases.get((g, s))) for s in scens) + " |")
    nfail = 0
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
                f"delay profile {p.get('profile')}, lateness target max {p.get('target_max')} half-sum max {p.get('half_max')} first {p.get('half_first')} "
                f"(s, frames), target above D for over {FOLLOW_S:.0f} s: {p.get('unmet_s')} s; D changes (s, from, to) {p.get('changes')}; "
                f"windows {p['windows']}"
            )
            for v in p["verdicts"]:
                L.append(f"    - verdict {v}")
        L.append("")
        nfail += not r["pass"]
    L += ["## Timing per case", "", "| game | scenario | player | ready s from frame 0 | frames/57.52 | avg % | min 5 s % | held % | underruns (after 5 s/total) | D end/max | profile/target max (half-sum max, frames) | target unmet 5 s, s | p95 ms | verdicts |", "|---|---|---|---|---|---|---|---|---|---|---|---|---|---|"]
    for (g, s), r in sorted(cases.items()):
        for p in r["players"]:
            exp = p["ready_frame"] / ARCADE_FPS if p["ready_frame"] else None
            f = lambda x, n=1: "-" if x is None else f"{x:.{n}f}"
            L.append(
                f"| {g} | {s} | {p['name']} | {f(p['ready_s'])} | {f(exp)} | {f(p['avg_speed'], 0)} | {f(p['min_window'], 0)} | "
                f"{f(p['held_pct'])} | {p['underruns']}/{p['underruns_total']} | {p['delay_end']}/{p['delay_max']} | "
                f"{p.get('profile') or '-'}/{p.get('target_max') if p.get('target_max') is not None else '-'} ({f(p.get('half_max'), 2)}) | {p.get('unmet_s', '-')} | {f(p.get('p95_ms'))} | "
                f"{'; '.join(p['verdicts']) or '-'} |"
            )
    open(os.path.join(out, "boot-matrix-report.md"), "w").write("\n".join(L) + "\n")
    total = len(cases)
    print(f"link-boot-matrix: {total - nfail} of {total} cases passed; report {os.path.join(out, 'boot-matrix-report.md')}")
    return 1 if nfail else 0


# The two-machine races (the link review's section 4, out/scratch/acceptance-races.md).
RACE_WARMUP_S = float(os.environ.get("WARMUP", "60"))  # the boot, the link check, coins and the selects
RACE_SPEED = 99.0
RACE_WINDOW = 95.0
# Changes of D in a race: smooth, at most this many in all; sharp (built to come back down in
# seconds: a spike costs up to 2 -> 3 -> 4 -> 3 -> 2) this many a spike episode, an episode being
# the `late` lines with the target above the lobby's D, those less than sharp's RACE_BACK_S
# apart counted as one.
RACE_CHANGES = 4
RACE_UNDERRUNS_10MIN = 2.0
# A freeze: an interval of the once-a-second `net` lines in which no frame was made, or one
# this much longer than a second (a paused player logs no `net` line). A freeze is a pause when
# a machine of the race logged one (`resume  paused N s; clock reset (epoch at frame F ...)`)
# within the D in force (+ 1) of the frames the freeze spans: the paused machine stops at F, the
# others wait at F + D or so. A pause is left out of the race's numbers; any other freeze fails.
RACE_GAP_S = 2.5
# After a calm link (the lateness target back at or below the lobby's D), D back at or below
# the lobby's D within this many seconds, by profile.
RACE_BACK_S = {"sharp": 10.0, "smooth": 60.0}
# The verdicts of the Network class that speak of lateness (crates/play/src/netverdict.rs), and
# how far back a `late` line with the target above D excuses one.
NET_VERDICTS = ("The network is slower", "Network spikes")
RACE_VERDICT_LOOKBACK_S = 5.0
# ... and how far after it: the `late` lines come once a second, so a verdict on a spike's
# rising edge can come before the line that shows the target above D.
RACE_VERDICT_AHEAD_S = 2.0


def spike_episodes(late, d0, gap_s):
    """The spike episodes of `late` lines: runs of the target above `d0`, those less than `gap_s`
    apart one episode."""
    eps, last = 0, None
    for x in late:
        if x[3] is not None and x[3] > d0:
            if last is None or x[0] - last > gap_s:
                eps += 1
            last = x[0]
    return eps


def race_freezes(pts, pause_frames=(), stop_spans=()):
    """A race's freezes (see RACE_GAP_S) in the intervals k (pts[k] to pts[k + 1]): (the pauses,
    the other freezes, each as (from s, length s) with the partial second at each edge when it
    runs under RACE_WINDOW, the intervals left out of the speed, the windows and the underruns:
    the pauses with those edges; a 5 s window holding an edge would read about 90%), and the
    stops (#54): the intervals within the D in force (+ 1) of the frames (from, to) a machine of
    the race logged a stop in (`stop_spans`), as (from s, length s), left out as a pause is: a
    machine's own stall is the verdict's to name, not the link's."""
    def stopped(f0, f1, tol):
        return any(a - tol <= f1 and f0 <= b + tol for a, b in stop_spans)

    rate = [(b[1] - a[1]) / (b[0] - a[0]) / ARCADE_FPS * 100 if b[0] > a[0] else 0.0 for a, b in zip(pts, pts[1:])]
    frozen = {k for k, (a, b) in enumerate(zip(pts, pts[1:])) if b[1] == a[1] or b[0] - a[0] > RACE_GAP_S}
    runs = []  # consecutive frozen intervals
    for k in sorted(frozen):
        if runs and runs[-1][-1] == k - 1:
            runs[-1].append(k)
        else:
            runs.append([k])
    pauses, others, out = [], [], set()
    for run in runs:
        lo, hi = run[0], run[-1]
        if lo - 1 >= 0 and lo - 1 not in frozen and rate[lo - 1] < RACE_WINDOW:
            lo -= 1
        if hi + 1 < len(rate) and hi + 1 not in frozen and rate[hi + 1] < RACE_WINDOW:
            hi += 1
        tol = max(pts[k][2] for k in run) + 1
        f0, f1 = pts[run[0]][1], pts[run[-1] + 1][1]
        span = (pts[lo][0], round(pts[hi + 1][0] - pts[lo][0], 1))
        if any(f0 - tol <= f <= f1 + tol for f in pause_frames) or stopped(f0, f1, tol):
            pauses.append(span)
            out |= set(range(lo, hi + 1))
        else:
            others.append(span)
    stops = []
    for k, (a, b) in enumerate(zip(pts, pts[1:])):
        if k not in out and stopped(a[1], b[1], a[2] + 1):
            out.add(k)
            if stops and abs(stops[-1][0] + stops[-1][1] - a[0]) < 0.01:
                stops[-1] = (stops[-1][0], round(b[0] - stops[-1][0], 1))
            else:
                stops.append((a[0], round(b[0] - a[0], 1)))
    return pauses, others, out, stops


def race_judge(i, p, pause_frames=None, stop_spans=None):
    """One machine of a race: (checks as (ok, text), lines to print), or None and why.
    `pause_frames`: the frames every machine of the race paused at (default: this one's);
    `stop_spans`: the frames (from, to) every machine logged a stop in (default: this one's)."""
    net = p["net"]
    if len(net) < 10:
        return None, "too few net lines (was it run with --perf-log?)"
    start, end = net[0][0] + RACE_WARMUP_S, net[-1][0] - 5.0
    pts = [x for x in net if start <= x[0] <= end]
    if len(pts) < 2:
        return None, f"under {RACE_WARMUP_S:.0f} s of net lines after the warm-up"
    if pause_frames is None:
        pause_frames = [f for _t, _s, f in p["pauses"]]
    if stop_spans is None:
        stop_spans = p.get("stops", [])
    pauses, others, out, stops = race_freezes(pts, pause_frames, stop_spans)
    # The seconds of the pauses and stops, by time, for the checks that count seconds.
    away = [(t, t + n) for t, n in pauses + stops]

    def away_s(a, b):
        return sum(max(0.0, min(b, y) - max(a, x)) for x, y in away)
    pairs = list(zip(pts, pts[1:]))
    made = sum(b[1] - a[1] for k, (a, b) in enumerate(pairs) if k not in out)
    secs = sum(b[0] - a[0] for k, (a, b) in enumerate(pairs) if k not in out)
    avg = made / secs / ARCADE_FPS * 100 if secs else None
    wins = []
    i0 = 0
    while i0 < len(pts):
        j = i0 + 1
        while j < len(pts) and pts[j][0] - pts[i0][0] < WINDOW_S:
            j += 1
        if j >= len(pts):
            break
        if not any(k in out for k in range(i0, j)):
            wins.append((pts[i0][0], (pts[j][1] - pts[i0][1]) / (pts[j][0] - pts[i0][0]) / ARCADE_FPS * 100))
        i0 = j
    low = min(wins, key=lambda w: w[1]) if wins else None
    a, b = pts[0], pts[-1]
    held = (b[6] - a[6]) / (b[5] - a[5]) * 100 if b[5] > a[5] else 0.0
    mins = secs / 60
    # Underruns: those in the intervals left out (a pause and its edges) are not the link's.
    under = sum(y[4] - x[4] for k, (x, y) in enumerate(pairs) if k not in out)
    under_out = b[4] - a[4] - under
    changes = [c for c in p["changes"] if c[0] >= net[0][0]]
    late = [x for x in p["late"] if start <= x[0] <= end]
    profile = p.get("profile") or "sharp"
    # D back at (or below) the lobby's after a calm link: each time the target falls back to the
    # lobby's D, D is there within RACE_BACK_S (unless the target rises again first).
    d0, back_s = net[0][2], RACE_BACK_S.get(profile, RACE_BACK_S["sharp"])
    slow_back, not_judged = [], []
    for k, x in enumerate(late):
        if x[3] is None or x[3] > d0 or k == 0 or late[k - 1][3] is None or late[k - 1][3] <= d0:
            continue
        calm = x[0]
        rise = next((y[0] for y in late[k:] if y[3] is not None and y[3] > d0), None)
        back = next((y[0] for y in late[k:] if y[1] <= d0), None)
        if back is not None and (rise is None or back <= rise):
            # (the `late` lines come once a second; a pause or a stop between is not the profile's)
            if back - calm - away_s(calm, back) > back_s + 1.0:
                slow_back.append((round(calm), round(back - calm - away_s(calm, back), 1)))
        elif rise is not None and rise - calm - away_s(calm, rise) <= back_s:
            continue  # the target rose again before D was due back
        elif (lim := rise if rise is not None else late[-1][0]) - calm - away_s(calm, lim) < back_s:
            not_judged.append(round(calm))
        else:
            slow_back.append((round(calm), None))
    # A Network verdict about lateness while the lateness fits D: no `late` line of the
    # RACE_VERDICT_LOOKBACK_S before it with the target above D, nor with D at the profile's
    # ceiling (the target stops there: lateness beyond it is held, sharp's short holds by design,
    # and the verdict says so rightly).
    ceiling = PROFILES.get(profile, PROFILES["sharp"])[0]
    # The changes of D allowed: smooth's in all, sharp's a spike episode (from the first net line,
    # as the changes are counted).
    if profile == "smooth":
        most, per = RACE_CHANGES, ""
    else:
        # Episodes above the D the race rests at (the lobby can start above it: a jittery
        # link's lobby D 4 rests at 3, and every burst takes it back to 4).
        rest = min([d0] + [x[1] for x in late])
        eps = spike_episodes([x for x in p["late"] if x[0] >= net[0][0]], rest, back_s)
        most, per = RACE_CHANGES * max(eps, 1), f", {RACE_CHANGES} a spike episode on {profile}: {eps} episodes"
    # Or, however many steps a spike takes (2 -> 5 -> 2 is six): no more swings of direction
    # than the way down from the lobby's D and one up and one down an episode. Flapping is
    # swings, not steps.
    runs = sum(1 for k, c in enumerate(changes) if k == 0 or (c[2] > c[1]) != (changes[k - 1][2] > changes[k - 1][1]))
    first_down = bool(changes) and changes[0][2] < changes[0][1]
    swings_ok = profile != "smooth" and runs <= first_down + 2 * max(eps, 1)
    # A spike verdict is also right when frames were held in the RACE_VERDICT_LOOKBACK_S before
    # it: a burst of a few late records holds the game without moving the lateness target (a
    # percentile), so the target fits D and the verdict still names what happened. A verdict in
    # a pause or a stop (or its edges) is the pause's.
    def held_before(t):
        h = [x[6] for x in net if t - RACE_VERDICT_LOOKBACK_S - 1.0 <= x[0] <= t + 1.0]
        return len(h) >= 2 and h[-1] > h[0]
    unfit = []
    for t, v in p["verdicts"]:
        if not v.startswith(NET_VERDICTS) or not start <= t <= end:
            continue
        if any(a - 1.0 <= t <= b + 1.0 for a, b in away):
            continue
        if v.startswith("Network spikes") and held_before(t):
            continue
        near = [x for x in late if t - RACE_VERDICT_LOOKBACK_S <= x[0] <= t + RACE_VERDICT_AHEAD_S]
        if near and not any(x[3] is not None and x[3] > x[1] or x[1] >= ceiling for x in near):
            unfit.append((round(t), v[:40]))
    # The host's rise not made and any raise over the target, from the warm-up's end (the lobby
    # and the boot are not the race).
    unmet = [u for u in p["unmet"] if start <= p["t0"] + u[0] <= end]
    overshoot = [o for o in p["overshoot"] if start <= p["t0"] + o[0] <= end]
    checks = [
        (not others, f"freezes not from a pause (s, length s): {[(round(t), n) for t, n in others[:20]] or 'none'}"),
        (avg is not None and avg >= RACE_SPEED, f"speed {avg and round(avg, 1)}% (want {RACE_SPEED:.0f}%+)"),
        (low is None or low[1] >= RACE_WINDOW, f"lowest 5 s window {low and round(low[1])}% at {low and round(low[0])} s (want {RACE_WINDOW:.0f}%+)"),
        (held < HELD_MAX, f"held {held:.2f}% of boundaries (want under {HELD_MAX:.0f}%)"),
        (under <= RACE_UNDERRUNS_10MIN * max(mins, 1) / 10, f"{under} underruns, {under / max(mins, 0.1) * 10:.1f} per 10 min (want {RACE_UNDERRUNS_10MIN:.0f} or fewer){f'; {under_out} more in pauses, left out' if under_out else ''}"),
        (len(changes) <= most or swings_ok, f"{len(changes)} changes of D in {runs} runs one way (want {most} or fewer{per}, or no more runs than one down and one up and down an episode): {[(round(t), x, y) for t, x, y in changes]}"),
        (not overshoot, f"raises more than 1 over the target: {[(round(t), x, y, tg) for t, x, y, tg in overshoot] or 'none'}"),
        (not unmet or i > 0, f"target above D for over {FOLLOW_S:.0f} s: {len(unmet)} s"),
        (not slow_back, f"D back at the lobby's D {d0} within {back_s:.0f} s of a calm ({profile}): {'late at (s, after s) ' + str(slow_back) if slow_back else 'yes'}{f'; not judged at {not_judged} s (the race ends first)' if not_judged else ''}"),
        (not unfit, f"Network verdicts while the lateness fits D: {unfit or 'none'}"),
    ]
    info = [
        f"D {net[0][2]} at the start, {net[-1][2]} at the end, at most {p.get('delay_max') or max(x[2] for x in net)}; "
        f"lateness target at most {p.get('target_max')}, half-sum at most {p.get('half_max')} frames"
    ]
    if stops:
        info.append(f"stops (#54; s, length s; a machine's game ran nothing for 250 ms or more; left out as a pause is): {[(round(t), n) for t, n in stops[:20]]}")
    if pauses:
        info.append(f"pauses (s, length s with the slow seconds at their edges; left out of the speed, the windows and the underruns): {[(round(t), n) for t, n in pauses[:20]]}")
    return (checks, info), None


def race_names(players):
    """Each log's (name, is the host), by the role it shows (a joiner's log names the host among
    its peers); a log with no peer lines is taken as the host when it comes first."""
    names, joiners = [], 0
    for i, p in enumerate(players):
        host = (p.get("role") or ("host" if i == 0 else "joiner")) == "host"
        joiners += not host
        names.append(("host" if host else f"join{joiners}", host))
    return names


def race_cmd(logs):
    """Judge a race's logs (see RACE_*): one block a machine, then the verdict lines side by side."""
    fails = []
    players = [player(path, "race") for path in logs]
    pause_frames = [f for p in players for _t, _s, f in p["pauses"]]
    stop_spans = [s for p in players for s in p["stops"]]
    for i, ((name, host), path, p) in enumerate(zip(race_names(players), logs, players)):
        res, why = race_judge(0 if host else 1, p, pause_frames, stop_spans)
        if res is None:
            fails.append(f"{name}: {why} in {path}")
            continue
        checks, info = res
        print(f"{name} ({os.path.basename(path)}): profile {p.get('profile')}")
        for ok, text in checks:
            print(f"  {'ok  ' if ok else 'FAIL'} {text}")
            if not ok:
                fails.append(f"{name}: {text}")
        for line in info:
            print(f"  {line}")
        for t, v in p["verdicts"]:
            print(f"  verdict {t:7.1f} s  {v}")
    print("race: " + ("PASS" if not fails else "FAIL\n  - " + "\n  - ".join(fails)))
    return 1 if fails else 0


def selftest():
    """The judges on made-up logs (`make link-judges-test`): each case fails without the rule it checks."""
    def stamp(t):
        return f"[{t:8.1f}s] "

    def race_log(secs=900.0, pauses=(), gap_pauses=(), outages=(), gap_outages=(), slow=(), under_at=(), late=None,
                 verdicts=(), d0=2, start_frac=0.37, held_frac=0.0, delays=(), profile="sharp", ready=None, extra=(),
                 scenario="race", after=None, stopped=(), holds_at=()):
        """A machine at the arcade rate, a net line a second (from `start_frac` s), frozen in
        `pauses` ((from, to) s; lines go on: it waits for the other machine's pause, logged here
        D frames behind) and `gap_pauses` (no lines: it paused, and logs its `resume` line),
        and in `outages` and `gap_outages` the same with no pause logged; at `slow` ((from, to,
        speed)); an underrun at each `under_at`; `late(t)` gives (D, target) a second; a
        boundary in `held_frac` held; a `delay` line for each (s, old D, new D, what the
        lateness asked for) of `delays`; `profile` in the late lines; the link hub's link ready at
        `ready` s; `extra` lines ((s, text)); read as `scenario` with `after` (`player`); frozen
        in `stopped` ((from, to) s) with a stop counted (#54) at its end; a hold at each `holds_at`."""
        lines, f, under, t = [], 0.0, 0, start_frac
        step = 0.01
        x = 0.0
        stops = tuple(pauses) + tuple(gap_pauses) + tuple(outages) + tuple(gap_outages) + tuple(stopped)
        while x < secs:
            rate = 1.0
            for a, b in tuple(pauses) + tuple(gap_pauses):
                if round(x, 2) == round(b, 2):
                    back = d0 if (a, b) in pauses else 0
                    lines.append(f"{stamp(b)}resume        paused {b - a:.1f} s; clock reset (epoch at frame {int(f) - back}, owed 0, 1.0 s since the last redraw)")
            if any(a <= x < b for a, b in stops):
                rate = 0.0
            for a, b, r in slow:
                if a <= x < b:
                    rate = r
            f += ARCADE_FPS * step * rate
            x = round(x + step, 6)
            if x >= t - 1e-9:
                under = sum(1 for u in under_at if u <= t)
                d, tg = late(t) if late else (d0, d0)
                if not any(a < t < b for a, b in tuple(gap_pauses) + tuple(gap_outages)):
                    nst = sum(1 for _a, b in stopped if b <= t)
                    held = 1 + int(f * held_frac) + sum(1 for h in holds_at if h <= t)
                    lines.append(f"{stamp(t)}net           frame {int(f)} D {d} held 0.1% lead +0.5 rtt 3.0 p95 4.0 queued_ms 60 audio_step 1.0000 underruns {under} boundaries {int(f)} held {held} held_ms 2 pacing exact delay {d} redraws 60/s stops {nst} stopped_ms {nst * 400}")
                    lines.append(f"{stamp(t)}late          D {d} target {tg} profile {profile} pairs P1-P2 0.50 offset P1 +0.1")
                t = round(t + 1.0, 6)
        for vt, v in verdicts:
            lines.append(f"{stamp(vt)}net verdict   {v}")
        for dt, old, new, asks in delays:
            lines.append(f"{stamp(dt)}delay         {old} -> {new} from frame {int(dt * ARCADE_FPS)} (auto): calm, held 0% of 4 s; the lateness asks for {asks} (P1 and P2: 0.00 frames)")
        if ready is not None:
            lines.append(f"{stamp(ready)}link          frame {int(ready * ARCADE_FPS)}: link ready")
        lines += [f"{stamp(xt)}{x}" for xt, x in extra]
        lines.sort(key=lambda l: float(l[1:9]))
        return player("made-up.log", scenario, after=after, lines=lines)

    def check(p, i=0):
        res, why = race_judge(i, p)
        assert res is not None, why
        return {t.split(" ")[0] + " " + t.split(" ")[1]: ok for ok, t in res[0]}, res

    def failed(p, word, i=0):
        res, _ = race_judge(i, p)
        return [t for ok, t in res[0] if not ok and word in t]

    n = 0
    # 1. A 20 s pause starting mid-second, at every alignment, lines going on or not: the
    #    partial seconds at its edges are left out with it (they read about 90% in a window).
    for gap in (False, True):
        for k in range(5):
            at = 296.5 + k * 0.23
            p = race_log(**({"gap_pauses": [(at, at + 20)]} if gap else {"pauses": [(at, at + 20)]}))
            bad = [t for ok, t in race_judge(0, p)[0][0] if not ok]
            assert not bad, f"pause at {at} s (no lines: {gap}): {bad}"
            n += 1
    # 2. A real slowdown is still caught next to nothing, and next to a pause.
    p = race_log(slow=[(400.0, 406.0, 0.85)])
    assert failed(p, "lowest 5 s window"), "a 6 s stretch at 85% passed"
    p = race_log(pauses=[(300.4, 320.4)], slow=[(321.0, 330.0, 0.85)])
    assert failed(p, "lowest 5 s window"), "a slowdown after a pause passed"
    n += 2
    # 3. Underruns in a pause (or its edges) are left out; others count.
    p = race_log(pauses=[(300.4, 320.4)], under_at=[305.0, 310.2, 320.6, 600.0])
    assert not failed(p, "underruns"), race_judge(0, p)[0][0]
    p = race_log(under_at=[100.0, 200.0, 300.0, 400.0, 500.0])
    assert failed(p, "underruns"), "5 underruns in 14 min passed"
    n += 2
    # 4. D back at the lobby's D after a calm: within 10 s (sharp) passes, 20 s fails, and a
    #    race that ends first is not judged.
    def spike(back):
        return lambda t: ((4, 4) if 300 <= t < 330 else (4, 2) if 330 <= t < 330 + back else (2, 2))
    assert not failed(race_log(late=spike(3)), "lobby's D")
    assert failed(race_log(late=spike(20)), "lobby's D"), "D back 20 s after the calm passed"
    p = race_log(late=lambda t: (4, 4) if 880 <= t < 890 else (4, 2) if t >= 890 else (2, 2))
    assert not failed(p, "lobby's D") and any("not judged" in t for _ok, t in race_judge(0, p)[0][0])
    n += 3
    # 5. A Network verdict while the lateness fits D fails; with the target above D just before, not.
    v = "Network spikes: records came up to 40 ms late both ways in the last 5 s"
    assert failed(race_log(verdicts=[(500.2, v)]), "Network verdicts"), "a spike verdict on a calm link passed"
    p = race_log(verdicts=[(500.2, v)], late=lambda t: (3, 4) if 497 <= t < 499 else (3, 3) if 499 <= t < 520 else (2, 2))
    assert not failed(p, "Network verdicts")
    assert not failed(race_log(verdicts=[(500.2, "Network fine: 0.1% of frames held.")]), "Network verdicts")
    n += 3
    # 5b. On a spike's rising edge the verdict can come before the `late` line that shows the
    #     target above D: one within RACE_VERDICT_AHEAD_S after it passes, one 4 s before fails.
    edge = lambda t: (3, 4) if 501 <= t < 503 else (3, 3) if 503 <= t < 520 else (2, 2)
    assert not failed(race_log(verdicts=[(500.2, v)], late=edge), "Network verdicts")
    assert failed(race_log(verdicts=[(497.0, v)], late=edge), "Network verdicts")
    # 5c. A burst that held frames with the target still at D (sharp's 95th percentile does not
    #     move for a few late records): its spike verdict is right; with no hold it is not, and
    #     a hold does not excuse a "slower" verdict.
    assert not failed(race_log(verdicts=[(500.2, v)], holds_at=[498.3, 498.4]), "Network verdicts")
    slower = "The network is slower: records came 30 ms late"
    assert failed(race_log(verdicts=[(500.2, slower)], holds_at=[498.3]), "Network verdicts")
    # 5d. A verdict in a pause (or a second after) is the pause's.
    assert not failed(race_log(verdicts=[(310.0, v)], pauses=[(300.5, 320.5)]), "Network verdicts")
    n += 3
    # 5e. The names follow the role a log shows: a joiner's log alone (or first) is no host.
    peer = lambda role: race_log(extra=[(50.0, f"netpeer       P1 {role} held 0% lead +0.0 rtt 5.0 p95 -")])
    assert [x for x, _ in race_names([peer("host")])] == ["join1"]
    assert [x for x, _ in race_names([peer("host"), peer("joiner"), peer("host")])] == ["join1", "host", "join2"]
    assert [x for x, _ in race_names([race_log(), race_log()])] == ["host", "join1"]
    n += 1
    # 6. judge_link, sharp: the time D reached 2 after the calm, not the D at the end; a run
    #    too short to judge says so.
    def link(back, end):
        late = [(float(t), 4 if back is None or t < 20 + back else 2, "sharp", 4 if t < 20 else 2, 1.0) for t in range(0, end)]
        changes = [(20.0 + back, 4, 2)] if back is not None and 20 + back < end else []
        p = {"delay_max": 4, "delay_start": 2, "delay_end": late[-1][1], "held_pct": 0.0, "underruns": 0, "unmet": [], "overshoot": [],
             "late": late, "changes": changes, "t0": 0.0, "t_end": float(end - 1), "calm_from": 19.0}
        p["back_at"] = changes[0][0] if changes else None
        return judge_link("e", "sharp", 1, p)
    assert link(3, 40) == ([], [])
    f, _ = link(14, 40)
    assert f and "15.0 s after" in f[0], f
    f, notes = link(None, 25)
    assert not f and notes and "not judged" in notes[0], (f, notes)
    f, _ = link(None, 40)
    assert f and "not back" in f[0], f
    n += 4
    # 7. Freezes with no pause logged (link outages) fail, lines going on or not, and stay in
    #    the speed; a pause logged at other frames does not excuse one; a pause the other
    #    machine logged (passed in) does.
    ten = [(100 + 60 * k + 0.5, 103 + 60 * k) for k in range(10)]
    for gap in (False, True):
        p = race_log(**({"gap_outages": ten} if gap else {"outages": ten}))
        assert failed(p, "freezes not from a pause"), f"ten 2.5 s outages passed (no lines: {gap})"
        assert failed(p, "speed"), f"ten 2.5 s outages left out of the speed (no lines: {gap})"
        n += 1
    p = race_log(gap_outages=[(400.5, 403.0)], gap_pauses=[(200.5, 220.5)])
    bad = failed(p, "freezes not from a pause")
    assert bad and "(400, " in bad[0] and "(200, " not in bad[0], bad
    p = race_log(outages=[(400.5, 420.5)])
    assert failed(p, "freezes not from a pause")
    f = int(400.5 * ARCADE_FPS)
    res, _ = race_judge(0, p, [f - 2])
    assert not [t for ok, t in res[0] if not ok], res[0]
    n += 2
    # 7b. A stop (#54: one machine's game ran nothing; the others waited) is left out as a pause
    #     is: on the machine that stopped, and on another machine given its frames; with its
    #     underruns. The same freeze with no stop logged fails.
    p = race_log(stopped=[(400.5, 401.3)], under_at=[401.0])
    assert not [t for ok, t in race_judge(0, p)[0][0] if not ok], race_judge(0, p)[0][0]
    assert any("stops (#54" in x for x in race_judge(0, p)[0][1])
    q = race_log(outages=[(400.5, 401.3)], under_at=[401.0, 500.0, 600.0])
    assert failed(q, "lowest 5 s window") and failed(q, "underruns")
    res, _ = race_judge(1, q, [], p["stops"])
    assert not failed(race_log(outages=[(400.5, 401.3)]), "freezes")  # under RACE_GAP_S: no freeze
    # A stop long enough to freeze whole seconds is no link freeze either.
    long_stop = race_log(stopped=[(400.5, 403.5)])
    assert not [t for ok, t in race_judge(0, long_stop)[0][0] if not ok], race_judge(0, long_stop)[0][0]
    assert not [t for ok, t in res[0] if not ok and ("window" in t or "underruns" in t)], res[0]
    n += 2
    # 7d. Sharp, one spike to its ceiling and back (six steps, one up run and one down) passes;
    #     flapping 2 -> 3 -> 2 three times in one episode fails.
    up = [(400.0 + k, 2 + k, 3 + k, 3 + k) for k in range(3)] + [(420.0 + k, 5 - k, 4 - k, 4 - k) for k in range(3)]
    spike5 = lambda t: (5, 5) if 400 <= t < 418 else (2, 2)
    assert not failed(race_log(late=spike5, delays=up), "changes of D"), race_judge(0, race_log(late=spike5, delays=up))[0][0]
    flap = [(400.0 + 2 * k, 2 + k % 2, 3 - k % 2, 3 - k % 2) for k in range(6)]
    assert failed(race_log(late=lambda t: (3, 3) if 400 <= t < 412 else (2, 2), delays=flap), "changes of D")
    n += 2
    # 7e. Sharp, a lobby at D 4 resting at 3 with bursts every minute taking it to 4 and back:
    #     each burst is an episode above the resting D, not none above the lobby's.
    rest3 = lambda t: (4, 4) if t < 15 or (t % 60) < 20 else (3, 3)
    ups = [(60.0 * k + 1, 3, 4, 4) for k in range(1, 4)] + [(60.0 * k + 25, 4, 3, 3) for k in range(0, 4)]
    assert not failed(race_log(late=rest3, d0=4, delays=ups, secs=240.0), "changes of D"), race_judge(0, race_log(late=rest3, d0=4, delays=ups, secs=240.0))[0][0]
    n += 1
    # 7c. A pause during a calm is not counted against D's way back down: a 20 s pause 2 s into
    #     the calm, D back 5 s of racing later, passes; D back 15 s of racing later still fails.
    def calm_pause(back):
        return lambda t: ((4, 4) if 300 <= t < 330 else (4, 2) if 330 <= t < 352 + back else (2, 2))
    assert not failed(race_log(late=calm_pause(5), gap_pauses=[(332.2, 352.2)]), "lobby's D")
    assert failed(race_log(late=calm_pause(15), gap_pauses=[(332.2, 352.2)]), "lobby's D")
    n += 2
    # 8. The host's check of the target above D counts from the warm-up's end, not the lobby.
    p = race_log(late=lambda t: (2, 4) if 20 <= t < 40 else (2, 2))
    assert not failed(p, "target above D"), "a target above D in the warm-up failed the race"
    p = race_log(late=lambda t: (2, 4) if 200 <= t < 220 else (2, 2))
    assert failed(p, "target above D")
    # A target a second above D right after a raise (smooth, one change a second), back to D the
    # next second, is no rise not made; one that stays above D for 5 s is.
    blip = lambda t: (6, 7) if 300 <= t < 301 else (6, 6) if 299 <= t < 330 else (2, 2)
    assert not failed(race_log(late=blip, profile="smooth"), "target above D"), "a 1 s target blip failed"
    stay = lambda t: (6, 7) if 300 <= t < 306 else (6, 6) if 299 <= t < 330 else (2, 2)
    assert failed(race_log(late=stay, profile="smooth"), "target above D"), "a target 6 s above D passed"
    n += 1
    # 9. A clean link (a) and a slow joiner (d): D above its start, held share at 2% or more;
    #    underruns fail a clean link only (a slow joiner's are judged against the clean run's).
    def lp(**kw):
        p = {"delay_max": 2, "delay_start": 2, "delay_end": 2, "held_pct": 0.1, "underruns": 0, "unmet": [], "overshoot": [],
             "late": [], "changes": [], "t0": 0.0, "t_end": 60.0, "calm_from": None, "back_at": None}
        p.update(kw)
        return p
    for scen in ("a", "d"):
        assert judge_link(scen, "sharp", 1, lp()) == ([], []), scen
        f, _ = judge_link(scen, "sharp", 1, lp(delay_max=3))
        assert f and "D rose from 2 to 3" in f[0], (scen, f)
        f, _ = judge_link(scen, "sharp", 1, lp(held_pct=2.0))
        assert f and "held 2.0%" in f[0], (scen, f)
        n += 1
    f, _ = judge_link("a", "sharp", 1, lp(underruns=1))
    assert f and "underruns on a clean link" in f[0], f
    assert judge_link("d", "sharp", 1, lp(underruns=1)) == ([], [])
    n += 1
    # 10. Spikes: the profile's ceiling; on the host, the target not met within 5 s and a raise
    #     over the target + 1 (a joiner follows the host and is not judged on them); a raise
    #     after the calm on any player.
    f, _ = judge_link("e", "sharp", 1, lp(delay_start=5, delay_max=6))
    assert f and "over the sharp profile's ceiling 5" in f[0], f
    assert judge_link("es", "smooth", 1, lp(delay_start=5, delay_max=8)) == ([], [])
    f, _ = judge_link("e", "sharp", 0, lp(unmet=[(12.0, 4, 3)]))
    assert f and "lateness target 4 at 12 s, but D only 3" in f[0], f
    f, _ = judge_link("e", "sharp", 0, lp(overshoot=[(12.0, 2, 5, 3)]))
    assert f and "D raised 2 -> 5 at 12 s, over the lateness target" in f[0], f
    assert judge_link("e", "sharp", 1, lp(unmet=[(12.0, 4, 3)], overshoot=[(12.0, 2, 5, 3)])) == ([], [])
    late = [(float(t), 2, "sharp", 4 if t < 20 else 2, 1.0) for t in range(60)]
    f, _ = judge_link("e", "sharp", 1, lp(delay_max=3, late=late, calm_from=19.0, changes=[(30.0, 2, 3)]))
    assert f and "D raised 2 -> 3 at 30 s, after the target was back at 2" in f[0], f
    assert judge_link("e", "sharp", 1, lp(delay_max=3, late=late, calm_from=19.0, changes=[(19.5, 2, 3), (25.0, 3, 2)]))[0] == []
    n += 4
    # 11. Smooth: D back at 2 within 60 s of the calm, timed by the change; a D that stalls
    #     above 2 fails; a run that ends sooner is not judged.
    def smooth(path, end):
        late = [(float(t), 7, "smooth", 7 if t < 20 else 2, 1.0) for t in range(end)]
        ch = [c for c in path if c[0] < end]
        d_end = ch[-1][2] if ch else 7
        back = next((t for t, a, b in ch if b == CALM_D and b < a), None)
        return judge_link("es", "smooth", 1, lp(delay_start=7, delay_max=7, delay_end=d_end, late=late, changes=ch, t_end=float(end - 1), calm_from=19.0, back_at=back))
    assert smooth([(50.0, 7, 2)], 100) == ([], [])
    f, _ = smooth([(50.0, 7, 3)], 100)
    assert f and "D 3 at the end, not back at 2 within 60 s" in f[0], f
    f, _ = smooth([(50.0, 7, 3), (85.0, 3, 2)], 100)
    assert f and "D back at 2 66.0 s after" in f[0], f
    f, notes = smooth([(50.0, 7, 3)], 60)
    assert not f and notes and "not judged" in notes[0], (f, notes)
    n += 4
    # 12. A 'Network fine' verdict just after a slow window misleads; after a fast one, not.
    def fine(slow):
        p = race_log(secs=120.0, slow=slow, verdicts=[(108.0, "Network fine: 0.1% of frames held.")])
        res = judge(None, {"scenario": "a", "nodes": "1"}, players=[p])
        return [f for f in res["fails"] if "misleading" in f]
    assert fine([(100.0, 106.0, 0.8)]), "'Network fine' after an 80% window passed"
    assert not fine([])
    n += 1
    # 13. Races: held share at 2% or more fails; more than 4 changes of D fail; a raise over
    #     the target + 1 fails after the warm-up but not in it (the lobby and the boot).
    assert failed(race_log(held_frac=0.025), "held"), "2.5% held passed"
    assert not failed(race_log(held_frac=0.015), "held")
    four = [(100.0 + 50 * k, 2 + k % 2, 3 - k % 2, 3 - k % 2) for k in range(4)]
    assert not failed(race_log(delays=four), "changes of D")
    assert failed(race_log(delays=four + [(400.0, 2, 3, 3)]), "changes of D"), "5 changes of D passed"
    # Sharp: 4 a spike episode (two Over Rev spikes, 2 -> 3 -> 4 -> 3 -> 2 each, pass); one
    # episode's 5 fail; smooth's 4 are for the race.
    up_down = lambda t0: [(t0, 2, 3, 3), (t0 + 2, 3, 4, 4), (t0 + 20, 4, 3, 3), (t0 + 25, 3, 2, 2)]
    two = lambda t: (4, 4) if 200 <= t < 215 or 500 <= t < 515 else (2, 2)
    assert not failed(race_log(delays=up_down(200.0) + up_down(500.0), late=two), "changes of D"), "two sharp spikes' 8 changes failed"
    assert failed(race_log(delays=up_down(200.0) + up_down(500.0), late=two, profile="smooth"), "changes of D"), "smooth's 8 passed"
    one = lambda t: (4, 4) if 200 <= t < 215 else (2, 2)
    assert failed(race_log(delays=up_down(200.0) + [(400.0, 2, 3, 3)], late=one), "changes of D"), "one episode's 5 changes passed"
    # Two bursts 5 s apart are one episode.
    close = lambda t: (4, 4) if 200 <= t < 205 or 210 <= t < 215 else (2, 2)
    assert failed(race_log(delays=up_down(200.0) + up_down(230.0)[:1], late=close), "changes of D")
    assert failed(race_log(delays=[(300.0, 2, 5, 3)]), "raises more than 1"), "a raise 2 over the target passed"
    assert not failed(race_log(delays=[(300.0, 2, 4, 3)]), "raises more than 1")
    assert not failed(race_log(delays=[(30.0, 2, 5, 3)]), "raises more than 1"), "a raise in the warm-up failed the race"
    n += 3
    # 14. The start-up resume line (epoch at frame 0: the wait for the lobby) is no pause.
    lines = [f"{stamp(3.9)}resume        paused 3.6 s; clock reset (epoch at frame 0, owed 0, no redraw since the last redraw)",
             f"{stamp(115.0)}resume        paused 20.0 s; clock reset (epoch at frame 4079, owed 0, 20.0 s since the last redraw)"]
    assert [x[2] for x in player("made-up.log", "race", lines=lines)["pauses"]] == [4079]
    n += 1
    # 15. Races on the sharp profile: a Network verdict with D at the ceiling (5, the target too:
    #     the target stops there) is the profile's holds, said rightly; below the ceiling, or
    #     on smooth (ceiling 8), with the target fitting D it is not.
    at5 = lambda t: (5, 5) if 450 <= t < 520 else (2, 2)
    at4 = lambda t: (4, 4) if 450 <= t < 520 else (2, 2)
    assert not failed(race_log(verdicts=[(500.2, v)], late=at5), "Network verdicts"), "a spike verdict at sharp's ceiling failed"
    late_v = "The network is slower than D allows: the records arrive 5.50 frames late both ways, which needs D = 7, and D is 5"
    assert not failed(race_log(verdicts=[(500.2, late_v)], late=at5), "Network verdicts")
    assert failed(race_log(verdicts=[(500.2, v)], late=at4), "Network verdicts"), "a spike verdict at D 4 = target passed"
    assert failed(race_log(verdicts=[(500.2, v)], late=at5, profile="smooth"), "Network verdicts"), "smooth at D 5 passed"
    n += 2
    # 16. A pause excuses the freeze at its own frames only: an outage 4 s after a logged pause,
    #     lines going on or not, still fails.
    for gap in (False, True):
        kw = {"gap_pauses": [(200.5, 220.5)], "gap_outages": [(224.5, 227.0)]} if gap else {"pauses": [(200.5, 220.5)], "outages": [(224.5, 227.0)]}
        bad = failed(race_log(**kw), "freezes not from a pause")
        assert bad and "(224, " in bad[0] and "(200, " not in bad[0], (gap, bad)
        n += 1
    # 17. The boot matrix's per-player judges (`judge`, a clean scenario): a run that is fine
    #     passes; average speed under PASS_AVG, a 5 s window under PASS_MIN_WINDOW, no link
    #     ready, a drop well before the end and a verdict but Network fine each fail it.
    def case(scen="a", **kw):
        kw.setdefault("ready", 8.0)
        p = race_log(secs=120.0, scenario=scen, **kw)
        return judge(None, {"scenario": scen, "nodes": "1"}, players=[p])["fails"]
    assert case() == [], case()
    f = case(slow=[(10.0, 120.0, 0.93)])
    assert any("average speed 93%" in x for x in f) and not any("window" in x for x in f), f
    f = case(slow=[(50.0, 56.0, 0.7)])
    assert any("a 5 s window at" in x for x in f) and not any("average" in x for x in f), f
    f = case(ready=None)
    assert any("link ready never reached" in x for x in f), f
    f = case(extra=[(40.0, "net link play: P2 dropped at frame 2300")])
    assert any("P2 dropped at frame 2300" in x for x in f), f
    assert case(extra=[(119.0, "net link play: P2 dropped at frame 6800")]) == [], "a drop at the end (the players stopped) failed"
    f = case(verdicts=[(60.0, v)])
    assert any("unexpected verdict in a clean scenario" in x for x in f), f
    assert not any("unexpected" in x for x in case("e", verdicts=[(60.0, v)])), "a spike verdict failed a spike scenario"
    assert case(verdicts=[(60.0, "P2 runs ahead by 1.2 frames (held 15%): check its pacing. Network fine.")]) == []
    n += 7
    # 18. The judged run ends at the frame the harness waits for (link ready + after): the
    #     players' stopping after it (slow frames, a D the stopping moved) is not judged.
    stopping = dict(ready=8.0, slow=[(80.0, 120.0, 0.5)], late=lambda t: (3, 3) if t >= 85 else (2, 2))
    p = race_log(secs=120.0, scenario="a", after=60.0, **stopping)
    assert p["stop_frame"] and p["avg_speed"] > 99 and p["delay_max"] == 2 and p["delay_end"] == 2, (p.get("avg_speed"), p.get("delay_max"))
    assert judge(None, {"scenario": "a", "nodes": "1"}, players=[p])["fails"] == []
    p = race_log(secs=120.0, scenario="a", **stopping)
    assert p["avg_speed"] < 95 and p["delay_max"] == 3, "the uncut run reads the stopping (the case above means something)"
    n += 1
    # 19. A slow joiner's underruns against the clean run's of the same game (`cross_judge`): up
    #     to 1 more passes, 2 more fail; the host's round trip p95 over the clean's + 5 ms fails d
    #     only (d5, d8, db: a note).
    def res(under, p95):
        return {"pass": True, "fails": [], "notes": [], "players": [{"name": "host", "underruns": under[0], "p95_ms": p95},
                                                                   {"name": "join1", "underruns": under[1], "p95_ms": None}]}
    cases = {("g", "a"): res((1, 0), 3.0), ("g", "d"): res((2, 1), 4.0), ("g", "d5"): res((1, 2), 9.0), ("h", "d"): res((0, 0), 9.0)}
    cross_judge(cases)
    assert cases[("g", "d")]["pass"] and cases[("g", "a")]["pass"], cases[("g", "d")]["fails"]
    assert not cases[("g", "d5")]["pass"] and "join1: 2 underruns against 0" in cases[("g", "d5")]["fails"][0], cases[("g", "d5")]
    assert len(cases[("g", "d5")]["fails"]) == 1 and "p95 9.0" in cases[("g", "d5")]["notes"][0], "d5's round trip judged"
    assert cases[("h", "d")]["pass"], "a game with no clean run judged"
    cases = {("g", "a"): res((0, 0), 3.0), ("g", "d"): res((0, 0), 8.5)}
    cross_judge(cases)
    assert not cases[("g", "d")]["pass"] and "more than 5 ms over" in cases[("g", "d")]["fails"][0]
    n += 2
    # 18. A run's report counts its own games and scenarios, not an earlier run's left in the folder.
    import tempfile
    base = "out/scratch" if os.path.isdir("out/scratch") else None
    with tempfile.TemporaryDirectory(dir=base) as out:
        for g, sc in (("srallyc", "a"), ("srallyc", "e"), ("overrev", "a"), ("daytona", "a")):
            os.makedirs(os.path.join(out, g, sc))
            json.dump({"pass": True}, open(os.path.join(out, g, sc, "result.json"), "w"))
        assert sorted(load_cases(out)[1]) == [("daytona", "a"), ("overrev", "a"), ("srallyc", "a"), ("srallyc", "e")]
        games, cases = load_cases(out, ("srallyc", "overrev"), ("a",))
        assert sorted(cases) == [("overrev", "a"), ("srallyc", "a")] and games == ["overrev", "srallyc"], (games, cases)
    n += 1
    print(f"link-boot-matrix judges: {n} cases passed")
    return 0


if __name__ == "__main__":
    if len(sys.argv) == 2 and sys.argv[1] == "selftest":
        sys.exit(selftest())
    if len(sys.argv) >= 3 and sys.argv[1] == "race":
        sys.exit(race_cmd(sys.argv[2:]))
    if len(sys.argv) == 3 and sys.argv[1] == "case":
        sys.exit(case_cmd(sys.argv[2]))
    if len(sys.argv) >= 3 and sys.argv[1] == "report":
        rest, scens = sys.argv[3:], ()
        if rest[:1] == ["--scenarios"] and len(rest) >= 2:
            scens, rest = tuple(rest[1].split()), rest[2:]
        sys.exit(report_cmd(sys.argv[2], tuple(rest), scens))
    sys.exit(__doc__)
