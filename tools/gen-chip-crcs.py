#!/usr/bin/env python3
"""Write crates/romset/src/games/chip_crcs.rs: the CRC-32 of each manifest chip, by SHA-1.

The manifests give each chip's SHA-1; a zip or 7z lists each member's CRC-32 and size in its
directory. With this table a scan can recognise a chip from an archive's directory alone,
without unpacking it (the load still checks the SHA-1). Only the pair (SHA-1, CRC-32) of a
chip is written, no ROM data. Run it with a ROM folder holding the sets:

    python3 -I tools/gen-chip-crcs.py rom
"""
import glob, hashlib, os, re, sys, zipfile

rom = sys.argv[1] if len(sys.argv) > 1 else "rom"
root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
games = os.path.join(root, "crates/romset/src/games")
wanted = set()
for f in glob.glob(os.path.join(games, "*.rs")):
    if os.path.basename(f) != "chip_crcs.rs":
        wanted |= set(re.findall(r'"([0-9a-f]{40})"', open(f).read()))
found = {}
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
    "//! CRC-32 of each manifest chip by SHA-1, made by `tools/gen-chip-crcs.py` (metadata only:",
    "//! no ROM data). A scan matches an archive member's directory CRC-32 and size against it, so it",
    "//! need not unpack the member; loading a set still checks the SHA-1.",
    "",
    "pub static CHIP_CRCS: &[(&str, u32)] = &[",
]
for sha in sorted(found):
    lines.append(f'    ("{sha}", 0x{found[sha]:08x}),')
lines.append("];")
open(os.path.join(games, "chip_crcs.rs"), "w").write("\n".join(lines) + "\n")
print(f"{len(found)} of {len(wanted)} manifest chips")
