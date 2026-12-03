#!/usr/bin/env python3
"""Check recomplauncher.json against RecompLauncher's JSON schema.

    tools/launcher-check.py [SCHEMA_FILE]

The schema is SCHEMA_FILE, else https://recomplauncher.com/schema/recomplauncher.json.
Needs the `jsonschema` package (`pip install jsonschema`, or a venv in
out/scratch). The games list is checked against romset by `make test`.
"""
import json
import sys
import urllib.request
from pathlib import Path

try:
    import jsonschema
except ImportError:
    sys.exit("launcher-check: needs the jsonschema package (pip install jsonschema)")

URL = "https://recomplauncher.com/schema/recomplauncher.json"
root = Path(__file__).resolve().parent.parent
doc = json.loads((root / "recomplauncher.json").read_text())
if len(sys.argv) > 1 and sys.argv[1]:
    schema = json.loads(Path(sys.argv[1]).read_text())
else:
    with urllib.request.urlopen(URL, timeout=30) as r:
        schema = json.load(r)
errors = sorted(jsonschema.Draft7Validator(schema).iter_errors(doc), key=lambda e: list(e.path))
for e in errors:
    print(f"recomplauncher.json: {'/'.join(map(str, e.path)) or '(top)'}: {e.message}")
if errors:
    sys.exit(1)
print(f"recomplauncher.json: valid ({len(doc.get('games', []))} games)")
