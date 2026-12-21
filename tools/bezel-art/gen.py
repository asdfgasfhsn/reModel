#!/usr/bin/env python3
"""Generate a frame's source image from a prompt file, with a pluggable backend
(docs/bezel-art.md, "Generate the art").

  gen.py NAME [--backend B] [--prompt FILE] [--out FILE]

NAME names tools/bezel-art/prompts/NAME.prompt and out/bezel-art/gen/NAME.png.
A backend is either a shell command template (`codex`, and the ones in
backends.txt or BEZEL_GEN_CMD_<NAME>) or one of the API backends below
(`openai`, `openrouter`, `comfyui`). Keys are read from the environment only;
they are never written to a file, a log or an error message.
Standard library only.
"""
import base64
import json
import os
import re
import subprocess
import sys
import time
import urllib.error
import urllib.parse
import urllib.request

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import recipe as R

# Command-template backends: the command runs in the output's folder with the
# prompt file's path in $PROMPT_FILE and the output path in $OUT ($OUT_NAME is its file name).
TEMPLATES = {
    "codex": 'timeout 900 codex exec --skip-git-repo-check -s workspace-write '
             '"Generate an image: $(cat "$PROMPT_FILE") Save it as $OUT_NAME in the current directory. '
             'Reply with the file path only." < /dev/null',
}
API_BACKENDS = ("openai", "openrouter", "comfyui")
DEFAULT_BACKEND = "codex"

OPENAI_BASE = "https://api.openai.com/v1"
# OpenRouter's images endpoint: POST /api/v1/images with model and prompt; the
# answer's data[] holds b64_json or url (https://openrouter.ai/docs/features/multimodal/image-generation).
OPENROUTER_BASE = "https://openrouter.ai/api/v1"
COMFY_URL = "http://127.0.0.1:8188"


class GenError(Exception):
    pass


def redact(text, secrets=()):
    """`text` with every secret and any Authorization header value removed."""
    text = str(text)
    for s in secrets:
        if s:
            text = text.replace(s, "[redacted]")
    text = re.sub(r"(?i)(authorization\s*[:=]\s*)(bearer\s+)?\S+", r"\1[redacted]", text)
    return re.sub(r"(?i)(bearer\s+)[A-Za-z0-9._\-]{8,}", r"\1[redacted]", text)


def need_key(env, *names):
    """The first of the variables `names` that is set; GenError naming them if none is."""
    for n in names:
        if env.get(n):
            return env[n]
    raise GenError("no API key: set " + (" or ".join(names)) + " in the environment (keys are read from there only)")


# ---- request building and response parsing (no network: tested on canned JSON) ----

def build_openai(prompt, env):
    """(url, headers, body) for an OpenAI-compatible POST {BASE_URL}/images/generations."""
    base = (env.get("BEZEL_GEN_BASE_URL") or OPENAI_BASE).rstrip("/")
    key = env.get("BEZEL_GEN_API_KEY") or env.get("OPENAI_API_KEY")
    if not key:
        # A local server often needs none: only the default hosted one insists.
        if (env.get("BEZEL_GEN_BASE_URL") or OPENAI_BASE).rstrip("/") == OPENAI_BASE:
            need_key(env, "BEZEL_GEN_API_KEY", "OPENAI_API_KEY")
    body = {"prompt": prompt, "n": 1}
    for k, var in (("model", "BEZEL_GEN_MODEL"), ("size", "BEZEL_GEN_SIZE"), ("quality", "BEZEL_GEN_QUALITY")):
        if env.get(var):
            body[k] = env[var]
    headers = {"Content-Type": "application/json"}
    if key:
        headers["Authorization"] = "Bearer " + key
    return base + "/images/generations", headers, body


def build_openrouter(prompt, env):
    """(url, headers, body) for POST https://openrouter.ai/api/v1/images."""
    key = need_key(env, "OPENROUTER_API_KEY")
    if not env.get("BEZEL_GEN_MODEL"):
        raise GenError("openrouter wants a model: set BEZEL_GEN_MODEL (an image model's id on openrouter.ai)")
    body = {"model": env["BEZEL_GEN_MODEL"], "prompt": prompt,
            "aspect_ratio": env.get("BEZEL_GEN_ASPECT") or "16:9", "response_format": "b64_json"}
    for k, var in (("size", "BEZEL_GEN_SIZE"), ("quality", "BEZEL_GEN_QUALITY")):
        if env.get(var):
            body[k] = env[var]
    return OPENROUTER_BASE + "/images", {"Content-Type": "application/json", "Authorization": "Bearer " + key}, body


def parse_images(doc):
    """The first image of an images answer: ("b64", bytes) or ("url", str). `doc` is the parsed JSON."""
    if not isinstance(doc, dict):
        raise GenError("the answer is not a JSON object")
    if isinstance(doc.get("error"), dict):
        raise GenError("the service said: " + str(doc["error"].get("message") or doc["error"]))
    data = doc.get("data")
    if not isinstance(data, list) or not data:
        raise GenError("the answer has no data[] of images")
    first = data[0]
    if isinstance(first, dict) and first.get("b64_json"):
        try:
            b = first["b64_json"]
            if b.startswith("data:"):
                b = b.split(",", 1)[1]
            return "b64", base64.b64decode(b, validate=False)
        except Exception:
            raise GenError("b64_json did not decode")
    if isinstance(first, dict) and first.get("url"):
        return "url", first["url"]
    raise GenError("data[0] has neither b64_json nor url")


def build_comfy(prompt, workflow_text, url):
    """(url, body) for ComfyUI's POST /prompt: the workflow (API format) with every
    string value "__PROMPT__" replaced by the prompt."""
    try:
        wf = json.loads(workflow_text)
    except ValueError:
        raise GenError("the ComfyUI workflow file is not JSON (export it with 'Save (API Format)')")
    hits = [0]

    def sub(x):
        if isinstance(x, str):
            if "__PROMPT__" in x:
                hits[0] += 1
            return x.replace("__PROMPT__", prompt)
        if isinstance(x, list):
            return [sub(i) for i in x]
        if isinstance(x, dict):
            return {k: sub(v) for k, v in x.items()}
        return x

    wf = sub(wf)
    if not hits[0]:
        raise GenError('the workflow has no "__PROMPT__" text to put the prompt in (use it as the text of the prompt node)')
    return url.rstrip("/") + "/prompt", {"prompt": wf}


def comfy_image(history, prompt_id):
    """(filename, subfolder, type) of the first image in a /history answer, or None while it is not done."""
    h = history.get(prompt_id) if isinstance(history, dict) else None
    if not h:
        return None
    status = (h.get("status") or {})
    if status.get("status_str") == "error":
        raise GenError("ComfyUI reported an error running the workflow")
    for node in (h.get("outputs") or {}).values():
        for im in node.get("images") or []:
            return im.get("filename"), im.get("subfolder", ""), im.get("type", "output")
    return None


# ---- the network ----

LOCAL_HOSTS = ("localhost", "127.0.0.1", "::1")


def url_ok(url):
    """https, or http to this machine: the only places a returned link may be fetched from."""
    p = urllib.parse.urlsplit(url)
    return p.scheme == "https" or (p.scheme == "http" and (p.hostname or "").lower() in LOCAL_HOSTS)


class _Redirects(urllib.request.HTTPRedirectHandler):
    """Follows a redirect only to a place url_ok allows."""

    def redirect_request(self, req, fp, code, msg, headers, newurl):
        if not url_ok(newurl):
            raise GenError(f"redirected to {strip_userinfo(newurl)}, which is not https or this machine")
        return super().redirect_request(req, fp, code, msg, headers, newurl)


def opener():
    """http and https only (no file:, ftp: or data:), redirects checked."""
    o = urllib.request.OpenerDirector()
    for h in (urllib.request.ProxyHandler(), urllib.request.HTTPHandler(), urllib.request.HTTPSHandler(),
              urllib.request.HTTPDefaultErrorHandler(), _Redirects(), urllib.request.HTTPErrorProcessor()):
        o.add_handler(h)
    return o


def http(url, headers, body=None, secrets=(), timeout=600, method=None, limit=R.MAX_BYTES):
    """The answer's bytes (at most `limit`). The key goes in an unredirected header, so a
    redirect to another host does not carry it."""
    data = json.dumps(body).encode() if body is not None else None
    plain = {k: v for k, v in headers.items() if k.lower() != "authorization"}
    req = urllib.request.Request(url, data=data, headers=plain, method=method or ("POST" if body is not None else "GET"))
    for k, v in headers.items():
        if k.lower() == "authorization":
            req.add_unredirected_header(k, v)
    try:
        with opener().open(req, timeout=timeout) as r:
            got = r.read(limit + 1)
        if len(got) > limit:
            raise GenError(f"the answer from {strip_userinfo(url)} is over {limit // (1024 * 1024)} MB")
        return got
    except GenError:
        raise
    except urllib.error.HTTPError as e:
        detail = ""
        try:
            detail = e.read(2000).decode("utf-8", "replace")[:500]
        except Exception:
            pass
        e.close()
        raise GenError(redact(f"HTTP {e.code} from {strip_userinfo(url)}: {detail}", secrets))
    except Exception as e:
        raise GenError(redact(f"cannot reach {strip_userinfo(url)}: {e}", secrets))


def strip_userinfo(url):
    p = urllib.parse.urlsplit(url)
    host = p.hostname or ""
    if p.port:
        host += f":{p.port}"
    return urllib.parse.urlunsplit((p.scheme, host, p.path, "", ""))


def images_backend(build, prompt, env):
    url, headers, body = build(prompt, env)
    secrets = [env.get(v) for v in ("BEZEL_GEN_API_KEY", "OPENAI_API_KEY", "OPENROUTER_API_KEY")]
    raw = http(url, headers, body, secrets)
    try:
        kind, val = parse_images(json.loads(raw))
    except ValueError:
        raise GenError("the answer is not JSON")
    except GenError as e:
        raise GenError(redact(e, secrets))
    if kind == "b64":
        return val, strip_userinfo(url)
    # A signed download link: fetched without the key (it belongs to the service, not the link's host),
    # and only from https or this machine.
    if not url_ok(val):
        raise GenError(f"the answer's image link {strip_userinfo(val)} is not https (or this machine): not fetched")
    return http(val, {}, None, secrets), strip_userinfo(url)


def comfy_backend(prompt, env):
    url = env.get("BEZEL_GEN_COMFYUI_URL") or env.get("COMFYUI_URL") or COMFY_URL
    wf = env.get("BEZEL_GEN_COMFYUI_WORKFLOW")
    if not wf or not os.path.isfile(wf):
        raise GenError("comfyui wants BEZEL_GEN_COMFYUI_WORKFLOW=FILE (an API-format workflow with \"__PROMPT__\" as the prompt text)")
    with open(wf) as f:
        endpoint, body = build_comfy(prompt, f.read(), url)
    ans = json.loads(http(endpoint, {"Content-Type": "application/json"}, body))
    pid = ans.get("prompt_id") if isinstance(ans, dict) else None
    if not pid:
        raise GenError("ComfyUI gave no prompt_id")
    deadline = time.time() + int(env.get("BEZEL_GEN_TIMEOUT") or 900)
    while time.time() < deadline:
        found = comfy_image(json.loads(http(f"{url.rstrip('/')}/history/{pid}", {})), pid)
        if found:
            fn, sub, typ = found
            q = urllib.parse.urlencode({"filename": fn, "subfolder": sub, "type": typ})
            return http(f"{url.rstrip('/')}/view?{q}", {}), strip_userinfo(url)
        time.sleep(2)
    raise GenError("ComfyUI did not finish in time (BEZEL_GEN_TIMEOUT seconds)")


# ---- command templates ----

def templates(env, path=None):
    """The command-template backends: built in, backends.txt (NAME = command), BEZEL_GEN_CMD_<NAME>."""
    t = dict(TEMPLATES)
    path = path or os.path.join(R.HERE, "backends.txt")
    if os.path.isfile(path):
        with open(path) as f:
            lines = f.read().splitlines()
        for line in lines:
            line = line.strip()
            if not line or line.startswith("#") or "=" not in line:
                continue
            k, v = line.split("=", 1)
            t[k.strip().lower()] = v.strip()
    for k, v in env.items():
        if k.startswith("BEZEL_GEN_CMD_") and v:
            t[k[len("BEZEL_GEN_CMD_"):].lower()] = v
    return t


def run_template(cmd, prompt_file, out, env):
    e = dict(os.environ)
    e.update({"PROMPT_FILE": os.path.abspath(prompt_file), "OUT": os.path.abspath(out), "OUT_NAME": os.path.basename(out)})
    cwd = os.path.dirname(os.path.abspath(out))
    log = os.path.abspath(out) + ".log"
    with open(log, "w") as lf:
        p = subprocess.run(["sh", "-c", cmd], cwd=cwd, env=e, stdout=lf, stderr=subprocess.STDOUT)
    if p.returncode != 0:
        raise GenError(f"the command failed (exit {p.returncode}); its output is in {log}")
    if not os.path.isfile(out):
        raise GenError(f"the command ran but {out} is not there; its output is in {log}")
    return os.path.abspath(out)


# ---- the record ----

def record(out, backend, prompt, where, env=None):
    """OUT.gen.txt: the backend and the prompt used (never a key)."""
    env = os.environ if env is None else env
    lines = [f"backend: {backend}", f"date: {time.strftime('%Y-%m-%d %H:%M:%S')}"]
    if where:
        lines.append(f"service: {where}")
    if env.get("BEZEL_GEN_MODEL") and backend in ("openai", "openrouter"):
        lines.append(f"model: {env['BEZEL_GEN_MODEL']}")
    lines += ["prompt:", prompt.rstrip(), ""]
    with open(out + ".gen.txt", "w") as f:
        f.write("\n".join(lines))


def generate(name, backend=None, prompt_file=None, out=None, env=None):
    env = os.environ if env is None else env
    backend = (backend or env.get("BEZEL_GEN_BACKEND") or DEFAULT_BACKEND).lower()
    prompt_file = prompt_file or os.path.join(R.PROMPTS, name + ".prompt")
    out = out or os.path.join(R.ART, "gen", name + ".png")
    if not os.path.isfile(prompt_file):
        raise GenError(f"no prompt file {prompt_file}")
    with open(prompt_file) as f:
        prompt = f.read().strip()
    if not prompt:
        raise GenError(f"{prompt_file} is empty")
    os.makedirs(os.path.dirname(os.path.abspath(out)), exist_ok=True)
    where = ""
    cmds = templates(env)
    if backend == "openai":
        data, where = images_backend(build_openai, prompt, env)
    elif backend == "openrouter":
        data, where = images_backend(build_openrouter, prompt, env)
    elif backend == "comfyui":
        data, where = comfy_backend(prompt, env)
    elif backend in cmds:
        run_template(cmds[backend], prompt_file, out, env)
        data = None
    else:
        raise GenError(f"unknown backend {backend} (codex, openai, openrouter, comfyui, or one from backends.txt: {', '.join(sorted(cmds))})")
    if data is not None:
        kind = R.sniff(data[:16])
        if kind is None:
            raise GenError("the answer is not a PNG, WebP or JPEG image: nothing written")
        out = os.path.splitext(out)[0] + "." + kind
        with open(out, "wb") as f:
            f.write(data)
    else:
        with open(out, "rb") as f:
            kind = R.sniff(f.read(16))
        if kind is None:
            raise GenError(f"{out} (made by the command) is not a PNG, WebP or JPEG image")
        real = os.path.splitext(out)[0] + "." + kind
        if real != out:
            os.replace(out, real)
            out = real
    record(out, backend, prompt, where, env)
    return out


def main(argv):
    args = argv[1:]
    opts = {}
    for flag, key in (("--backend", "backend"), ("--prompt", "prompt_file"), ("--out", "out")):
        v = R.take(args, flag, __doc__)
        if v is not None:
            opts[key] = v
    if len(args) != 1 or args[0].startswith("--"):
        print(__doc__, file=sys.stderr)
        raise SystemExit(2)
    try:
        out = generate(args[0], **opts)
    except GenError as e:
        raise SystemExit(f"gen.py: {redact(e, [os.environ.get(v) for v in ('BEZEL_GEN_API_KEY', 'OPENAI_API_KEY', 'OPENROUTER_API_KEY')])}")
    print(f"{out} (backend and prompt in {out}.gen.txt)")


if __name__ == "__main__":
    main(sys.argv)
