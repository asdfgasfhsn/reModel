#!/usr/bin/env python3
"""Time and peak memory of a cold by-content scan through many large solid 7z archives.

Makes N solid .7z archives of synthetic 512 KB members (unique contents, no ROM data) with a
7-Zip tool found on PATH (7zz, 7z, 7za), then runs `remodel --game GAME --rom DIR verify` on
them with the hash cache off, so every member is decoded and hashed to look for the game's
chips. Prints the wall time and the true peak resident memory of the run (ru_maxrss of the
children, in MiB). Scratch files go in the given folder and are deleted afterwards.

usage: tools/sevenz-bench.py REMODEL SCRATCH_DIR [ARCHIVES=20] [MEMBERS=220] [GAME=lastbrnx]
"""
import os, resource, shutil, subprocess, sys, time

remodel, scratch = sys.argv[1], sys.argv[2]
n_arch = int(sys.argv[3]) if len(sys.argv) > 3 else 20
n_mem = int(sys.argv[4]) if len(sys.argv) > 4 else 220
game = sys.argv[5] if len(sys.argv) > 5 else "lastbrnx"
tool = next((t for t in ("7zz", "7z", "7za") if shutil.which(t)), None)
if not tool:
    sys.exit("sevenz-bench: needs a 7-Zip tool (7zz, 7z or 7za) on PATH to make the archives")

work = os.path.join(scratch, "sevenz-bench")
shutil.rmtree(work, ignore_errors=True)
roms = os.path.join(work, "roms")
os.makedirs(roms)
size = 512 * 1024
base = bytes(range(251))
try:
    for a in range(n_arch):
        src = os.path.join(work, "src")
        shutil.rmtree(src, ignore_errors=True)
        os.makedirs(src)
        for m in range(n_mem):
            rot = (a * 31 + m * 7) % 251
            pat = base[rot:] + base[:rot]
            b = bytearray((pat * (size // 251 + 1))[:size])
            b[:4] = (a * 100000 + m).to_bytes(4, "little")  # unique, so no two members share a CRC
            b[300000:300004] = b[:4]
            open(os.path.join(src, f"chip{m}.bin"), "wb").write(b)
        subprocess.run([tool, "a", "-t7z", "-ms=on", "-mx=1", "-bso0", os.path.join(roms, f"set{a}.7z"), "."],
                       cwd=src, check=True, stdout=subprocess.DEVNULL)
    shutil.rmtree(os.path.join(work, "src"))
    env = dict(os.environ, REMODEL_ROM_CACHE="off")
    cmd = [os.path.join(os.path.dirname(os.path.abspath(__file__)), "capped"), remodel,
           "--game", game, "--rom", roms, "verify"]
    t = time.time()
    r = subprocess.run(cmd, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    secs = time.time() - t
    peak = resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss  # KiB on Linux, bytes on macOS
    mib = peak / (1024 * 1024 if sys.platform == "darwin" else 1024)
    last = r.stdout.strip().splitlines()[-1][:100] if r.stdout.strip() else ""
    print(f"sevenz-bench: {n_arch} solid 7z x {n_mem} members of 512 KB, {game} verify: {secs:.1f} s, peak {mib:.0f} MiB ({last})")
finally:
    shutil.rmtree(work, ignore_errors=True)
