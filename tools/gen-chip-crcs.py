#!/usr/bin/env python3
"""Write crates/romset/src/games/chip_crcs.rs: the CRC-32 of each manifest chip, by SHA-1.

The manifests give each chip's SHA-1; a zip or 7z lists each member's CRC-32 and size in its
directory. With this table a scan can recognise a chip from an archive's directory alone,
without unpacking it (the load still checks the SHA-1). Only the pair (SHA-1, CRC-32) of a
chip is written (identifiers, as a DAT file carries them), no ROM content. Regenerate it when a
game or chip is added to the manifests, from local sets. Run it with a ROM folder holding the sets
(zips and loose folders; a 7z set is not read, Python
has no 7z reader). It merges with the table already there:

    python3 -I tools/gen-chip-crcs.py rom
"""
import glob, hashlib, os, re, sys, zipfile, zlib

rom = sys.argv[1] if len(sys.argv) > 1 else "rom"
root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
games = os.path.join(root, "crates/romset/src/games")
wanted = set()
for f in glob.glob(os.path.join(games, "*.rs")):
    if os.path.basename(f) != "chip_crcs.rs":
        wanted |= set(re.findall(r'"([0-9a-f]{40})"', open(f).read()))
out = os.path.join(games, "chip_crcs.rs")
# What the table holds now stays unless the manifests no longer have the chip: running this on a
# folder with only some of the sets must not drop the others'.
found = {}
if os.path.exists(out):
    for sha, crc in re.findall(r'\("([0-9a-f]{40})", 0x([0-9a-f]{8})\)', open(out).read()):
        found[sha] = int(crc, 16)
before = set(found)
dropped = sorted(before - wanted)
for sha in dropped:
    del found[sha]
for d, _, names in os.walk(rom):  # loose chip files (a set folder)
    for n in names:
        if n.lower().endswith((".zip", ".7z")):
            continue
        data = open(os.path.join(d, n), "rb").read()
        sha = hashlib.sha1(data).hexdigest()
        if sha in wanted:
            found[sha] = zlib.crc32(data)
for z in sorted(glob.glob(os.path.join(rom, "*.zip"))):
    if os.path.basename(z).lower().startswith("m2emu"):
        continue
    with zipfile.ZipFile(z) as zf:
        for info in zf.infolist():
            if info.is_dir():
                continue
            sha = hashlib.sha1(zf.read(info)).hexdigest()
            if sha in wanted:
                found[sha] = info.CRC
lines = [
    "//! CRC-32 of each manifest chip, keyed by SHA-1, made by `tools/gen-chip-crcs.py` (identifiers only:",
    "//! no ROM content). A scan matches an archive member's directory CRC-32 and size against it, so it",
    "//! need not unpack the member; loading a set still checks the SHA-1.",
    "",
    "pub static CHIP_CRCS: &[(&str, u32)] = &[",
]
for sha in sorted(found):
    lines.append(f'    ("{sha}", 0x{found[sha]:08x}),')
lines.append("];")
open(out, "w").write("\n".join(lines) + "\n")
print(f"{len(found)} of {len(wanted)} manifest chips; {len(set(found) - before)} added")
if dropped:
    print(f"warning: dropped {len(dropped)} chips the manifests no longer list", file=sys.stderr)
missing = wanted - set(found)
if missing:
    print(f"warning: {len(missing)} manifest chips have no CRC-32 (their sets are not in {rom}; a scan hashes them)", file=sys.stderr)
