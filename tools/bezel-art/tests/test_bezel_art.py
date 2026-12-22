"""Tests of the bezel art tools: recipes, sidecars, generation backends (on
canned JSON, no network) and a cut of a synthetic image. No committed art."""
import json
import os
import shutil
import subprocess
import sys
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))
import cut as C  # noqa: E402
import gen as G  # noqa: E402
import recipe as R  # noqa: E402
import sidecar as S  # noqa: E402
import sheet as H  # noqa: E402

def read_bytes(path):
    with open(path, "rb") as f:
        return f.read()


def read(path):
    with open(path) as f:
        return f.read()


SCRATCH = os.path.join(R.ROOT, "out", "scratch", "test-bezel-art")


def tearDownModule():
    shutil.rmtree(SCRATCH, ignore_errors=True)


def scratch(name):
    d = os.path.join(SCRATCH, name)
    shutil.rmtree(d, ignore_errors=True)
    os.makedirs(d)
    return d


GOOD = """# A note
game = daytona
source = gen/x.png
window = 360,90,1200,900   # the hole
squeeze = 0.95
key = 0,0,360,1080
key = 1560,0,1920,1080
flood = 2,2
t0 = 4
t1 = 20
lighting = cabinet
layer = spill rows
keep = bottom 700-1220
streaks = speed
lamp = view1 300,1000,60,60 #ff4a4a view1   # a comment
lamp = go 100,1000,60,60 #fff start 0.2 1
"""


class Recipes(unittest.TestCase):
    def test_a_good_recipe_reads(self):
        r = R.parse(GOOD)
        self.assertEqual(R.window(r), [360, 90, 1200, 900])
        self.assertEqual(r["key"], ["0,0,360,1080", "1560,0,1920,1080"])
        self.assertEqual(r["lamp"][0], "view1 300,1000,60,60 #ff4a4a view1")
        self.assertEqual(r["lamp"][1], "go 100,1000,60,60 #fff start 0.2 1")
        self.assertEqual(r["game"], "daytona")

    def test_mistakes_are_said_with_the_line(self):
        bad = [
            ("source = a\n", "window = x,y,w,h is required"),
            ("window = 1,2,3,4\n", "source = IMAGE is required"),
            ("source = a\nwindow = 1,2,3\n", "window: want 4 whole numbers"),
            ("source = a\nwindow = 1,2,0,4\n", "above 0"),
            ("source = a\nwindow = 1,2,3,4\nfrob = 1\n", "recipe:3: unknown key frob"),
            ("source = a\nwindow = 1,2,3,4\nt0 = 30\nt1 = 20\n", "t1 must be above t0"),
            ("source = a\nwindow = 1,2,3,4\nsqueeze = 0\n", "squeeze must be above 0"),
            ("source = a\nwindow = 1,2,3,4\nflood = 1\n", "flood: want 2"),
            ("source = a\nwindow = 1,2,3,4\nsource = b\n", "source given twice"),
            ("source = a\nwindow = 1,2,3,4\nlamp = a 1,2,3,4 #fff\nlamp = a 1,2,3,4 #fff\n", "lamp a twice"),
            ("source = a\nwindow = 1,2,3,4\nlamp = a 1,2,3\n", "lamp = NAME"),
            ("source = a\nwindow = 1,2,3,4\njust words\n", "not key = value"),
        ]
        for text, want in bad:
            with self.assertRaises(R.RecipeError, msg=text) as c:
                R.parse(text)
            self.assertIn(want, str(c.exception), text)

    def test_every_shipped_recipe_reads_and_has_its_prompt(self):
        names = [f[:-7] for f in os.listdir(R.RECIPES) if f.endswith(".recipe")]
        self.assertGreaterEqual(len(names), 6)
        for n in names:
            path, r = R.load(n)
            self.assertTrue(r.get("game"), n)
            prompt = os.path.join(R.PROMPTS, os.path.splitext(os.path.basename(r["source"]))[0] + ".prompt")
            self.assertTrue(os.path.isfile(prompt), f"{n}: {prompt}")
            # And its sidecar comes out whatever the game's table has.
            for provided in (None, set(), {"game.speed", "lamp.start", "lamp.view1", "game.playing"}):
                text, _ = S.generate(r, provided)
                self.assertIn(f"lamp = {r['lamp'][0].split()[0]}", text) if r["lamp"] else None

    def test_names_and_paths(self):
        r = R.parse("source = gen/a.png\nwindow = 1,2,3,4\nname = foo\n")
        self.assertEqual(R.source_path(r), os.path.join(R.ART, "gen", "a.png"))
        self.assertTrue(R.frame_file("/x/park.recipe", r).endswith(os.path.join("frames", "park", "foo.webp")))
        self.assertEqual(R.default_name({"game": "vf2"}, "/x/arena.recipe"), "vf2")


class Sidecars(unittest.TestCase):
    def setUp(self):
        self.r = R.parse(GOOD)

    def binds(self, text):
        return [l for l in text.splitlines() if l.startswith("bind")]

    def test_the_follow_spans_and_a_seamless_wing_are_written_as_they_are(self):
        lines = ["extend = top 492-552, 1110-1158", "extend = 725-772 725-876 tile", "extend_max = 21:9",
                 "wing = left a.png seamless"]
        text, _ = S.generate(R.parse("source = a\nwindow = 1,2,30,40\n" + "\n".join(lines) + "\n"), set())
        for line in lines:
            self.assertIn(line, text.splitlines())

    def test_real_signals_come_first_and_the_controls_follow(self):
        text, notes = S.generate(self.r, {"game.speed", "lamp.view1", "lamp.start"})
        b = self.binds(text)
        self.assertEqual(b[0], "bind = streaks game.speed 0.1 0.9 0.1 1 smooth 250")
        self.assertEqual(b[1], "bind = streaks input.gas 0 1 0.1 1 smooth 350")
        self.assertIn("bind = view1 lamp.view1", b)
        self.assertEqual(b[b.index("bind = view1 lamp.view1") + 1], "bind = view1 input.view1 0 1 0.12 1 smooth 60")
        self.assertIn("bind = go lamp.start", b)
        self.assertIn("bind = go input.start 0 1 0.2 1 smooth 80", b)
        self.assertEqual(notes, [])
        self.assertIn("layer = streaks", text)
        self.assertIn("keep = bottom 700-1220", text)
        # This recipe has glass (key, flood), so the window is written: the alpha's areas may join.
        self.assertIn("window = 360,90,1200,900", text)
        plain, _ = S.generate(R.parse("source = a\nwindow = 1,2,30,40\n"), set())
        self.assertNotIn("window =", plain)
        forced, _ = S.generate(R.parse("source = a\nwindow = 1,2,30,40\nwindow_in_sidecar = yes\n"), set())
        self.assertIn("window = 1,2,30,40", forced)

    def test_a_game_without_the_signals_gets_the_controls_and_a_note_each(self):
        text, notes = S.generate(self.r, set())
        self.assertNotIn("game.speed", text)
        self.assertNotIn("lamp.view1", text)
        self.assertIn("bind = streaks input.gas 0 1 0.1 1 smooth 350", text)
        self.assertEqual(len(notes), 3, notes)
        text, _ = S.generate(self.r, None)
        self.assertIn("input.view1", text)

    def test_a_lamp_nothing_stands_in_for_is_steady_and_said(self):
        r = R.parse("source = a\nwindow = 1,2,3,4\nlamp = l 1,2,3,4 #fff leader\nlamp = s 1,2,3,4 #fff steady 0.6\n"
                    "spill = time_low\nstreaks = steady 0.35\nlamp = p 9,9,3,4 #fff playing\n")
        text, notes = S.generate(r, {"game.time_low", "lamp.leader", "game.playing"})
        self.assertIn("bind = l lamp.leader", text)
        self.assertIn("bind = s input.start 0 1 0.6 0.6", text)
        self.assertIn("bind = spill game.time_low 0 1 0 0.3 smooth 400 add", text)
        self.assertIn("bind = streaks input.start 0 1 0.35 0.35", text)
        self.assertIn("bind = p game.playing 0 1 0.3 1 smooth 200", text)
        text, notes = S.generate(r, set())
        self.assertNotIn("bind = spill", text)
        self.assertTrue(any("no control stands for it" in n for n in notes), notes)
        self.assertIn("bind = l input.start 0 1 0.3 0.3", text)

    def test_a_lamp_with_none_has_only_the_recipes_own_binds(self):
        r = R.parse("source = a\nwindow = 1,2,3,4\nlamp = n 1,2,3,4 #fff none\nlamp = d 9,9,3,4 #fff\n"
                    "bind = n game.wipeout 0 1 0.4 0\n")
        text, notes = S.generate(r, {"game.wipeout"})
        b = self.binds(text)
        self.assertEqual(b, ["bind = d input.start 0 1 0.5 0.5", "bind = n game.wipeout 0 1 0.4 0"])
        self.assertEqual(notes, [])

    def test_unknown_what_is_refused(self):
        r = R.parse("source = a\nwindow = 1,2,3,4\nlamp = l 1,2,3,4 #fff glow\n")
        with self.assertRaises(R.RecipeError):
            S.generate(r, set())

    def test_the_committed_round_trip_fixture_is_what_the_tool_writes(self):
        """crates/bezel reads this file and checks it against daytona's real signal table
        (check.rs, `a_sidecar_the_art_tool_wrote_checks_clean`): the two halves of the round
        trip, in the gate with no binary. UPDATE_FIXTURES=1 rewrites the file."""
        _, r = R.load(os.path.join(HERE, "fixtures", "round-trip.recipe"))
        text, _ = S.generate(r, {"game.speed", "lamp.view1"})
        fixture = os.path.join(R.ROOT, "crates", "bezel", "tests", "fixtures", "round-trip.txt")
        if os.environ.get("UPDATE_FIXTURES"):
            with open(fixture, "w") as f:
                f.write(text)
        self.assertEqual(read(fixture), text, "run UPDATE_FIXTURES=1 make bezel-art-test")

    def test_the_sidecar_reads_with_the_players_reader_when_a_cli_is_built(self):
        remodel = os.environ.get("REMODEL")
        if not remodel or not os.path.exists(os.path.abspath(remodel)):
            self.skipTest("REMODEL is not built")
        conv, ident = (["magick"], None) if shutil.which("magick") else (["convert"], None)
        if not shutil.which(conv[0]):
            self.skipTest("no ImageMagick")
        d = scratch("check")
        img = os.path.join(d, "daytona.png")
        subprocess.run(conv + ["-size", "400x300", "xc:#334", "-alpha", "set", "(", "-size", "400x300", "xc:none", "-fill", "white",
                               "-draw", "rectangle 60,30 339,239", ")", "-compose", "DstOut", "-composite", "png32:" + img], check=True)
        small = R.parse("source = a\nwindow = 60,30,280,210\nkey = 0,0,10,10\nlighting = cabinet\nstreaks = speed\n"
                        "lamp = view1 10,260,30,30 #ff4a4a view1\nlamp = go 50,260,30,30 #fff start 0.2 1\n")
        text, _ = S.generate(small, {"game.speed", "lamp.view1"})
        with open(os.path.join(d, "daytona.txt"), "w") as f:
            f.write(text)
        p = subprocess.run([os.path.abspath(remodel), "bezel", "check", img, "--game", "daytona"], capture_output=True, text=True)
        self.assertEqual(p.returncode, 0, p.stdout + p.stderr)


class Generation(unittest.TestCase):
    KEY = "sk-test-0123456789abcdef"

    def test_openai_builds_the_request_from_the_environment(self):
        url, headers, body = G.build_openai("a frame", {"OPENAI_API_KEY": self.KEY, "BEZEL_GEN_MODEL": "m1", "BEZEL_GEN_SIZE": "1536x1024"})
        self.assertEqual(url, "https://api.openai.com/v1/images/generations")
        self.assertEqual(headers["Authorization"], "Bearer " + self.KEY)
        self.assertEqual(body, {"prompt": "a frame", "n": 1, "model": "m1", "size": "1536x1024"})
        # BEZEL_GEN_API_KEY wins over OPENAI_API_KEY; the base URL is changeable.
        url, headers, body = G.build_openai("p", {"BEZEL_GEN_API_KEY": "other-key-1234", "OPENAI_API_KEY": self.KEY,
                                                  "BEZEL_GEN_BASE_URL": "http://localhost:8080/v1/", "BEZEL_GEN_QUALITY": "high"})
        self.assertEqual(url, "http://localhost:8080/v1/images/generations")
        self.assertEqual(headers["Authorization"], "Bearer other-key-1234")
        self.assertEqual(body["quality"], "high")
        self.assertNotIn("model", body)

    def test_a_missing_key_names_the_variables_and_a_local_server_needs_none(self):
        with self.assertRaises(G.GenError) as c:
            G.build_openai("p", {})
        self.assertIn("BEZEL_GEN_API_KEY", str(c.exception))
        self.assertIn("OPENAI_API_KEY", str(c.exception))
        url, headers, _ = G.build_openai("p", {"BEZEL_GEN_BASE_URL": "http://127.0.0.1:1234/v1"})
        self.assertNotIn("Authorization", headers)
        with self.assertRaises(G.GenError) as c:
            G.build_openrouter("p", {"BEZEL_GEN_MODEL": "x/y"})
        self.assertIn("OPENROUTER_API_KEY", str(c.exception))

    def test_openrouter_builds_its_images_request(self):
        url, headers, body = G.build_openrouter("a frame", {"OPENROUTER_API_KEY": self.KEY, "BEZEL_GEN_MODEL": "vendor/image-model"})
        self.assertEqual(url, "https://openrouter.ai/api/v1/images")
        self.assertEqual(headers["Authorization"], "Bearer " + self.KEY)
        self.assertEqual(body["model"], "vendor/image-model")
        self.assertEqual(body["prompt"], "a frame")
        self.assertEqual(body["aspect_ratio"], "16:9")
        self.assertEqual(body["response_format"], "b64_json")
        with self.assertRaises(G.GenError) as c:
            G.build_openrouter("p", {"OPENROUTER_API_KEY": self.KEY})
        self.assertIn("BEZEL_GEN_MODEL", str(c.exception))
        # The key is not used by the openai backend for openrouter, and not the other way round.
        with self.assertRaises(G.GenError):
            G.build_openai("p", {"OPENROUTER_API_KEY": self.KEY})

    def test_responses_with_b64_json_or_a_url_parse(self):
        import base64
        raw = b"\x89PNG\r\n\x1a\nfake"
        self.assertEqual(G.parse_images({"data": [{"b64_json": base64.b64encode(raw).decode()}]}), ("b64", raw))
        self.assertEqual(G.parse_images({"data": [{"b64_json": "data:image/png;base64," + base64.b64encode(raw).decode()}]}), ("b64", raw))
        self.assertEqual(G.parse_images({"created": 1, "data": [{"url": "https://x.example/a.png", "media_type": "image/png"}]}),
                         ("url", "https://x.example/a.png"))
        for bad in ({}, {"data": []}, {"data": [{}]}, {"data": "x"}, [], "text", None):
            with self.assertRaises(G.GenError, msg=bad):
                G.parse_images(bad)
        with self.assertRaises(G.GenError) as c:
            G.parse_images({"error": {"message": "billing hard limit reached"}})
        self.assertIn("billing hard limit reached", str(c.exception))

    def test_secrets_and_authorization_headers_are_redacted(self):
        t = G.redact(f"HTTP 401: Authorization: Bearer {self.KEY} and {self.KEY} again", [self.KEY])
        self.assertNotIn(self.KEY, t)
        self.assertIn("[redacted]", t)
        self.assertNotIn("abcdef", G.redact("authorization=Bearer abcdefghijklmnop"))
        self.assertEqual(G.strip_userinfo("https://user:pw@host.example:8443/v1/x?k=v"), "https://host.example:8443/v1/x")

    def test_comfyui_puts_the_prompt_in_the_workflow_and_finds_the_image(self):
        wf = json.dumps({"3": {"class_type": "CLIPTextEncode", "inputs": {"text": "__PROMPT__", "n": [1, 0]}}, "9": {"inputs": {"text": "bad"}}})
        url, body = G.build_comfy("a frame, no text", wf, "http://127.0.0.1:8188/")
        self.assertEqual(url, "http://127.0.0.1:8188/prompt")
        self.assertEqual(body["prompt"]["3"]["inputs"]["text"], "a frame, no text")
        self.assertEqual(body["prompt"]["9"]["inputs"]["text"], "bad")
        with self.assertRaises(G.GenError):
            G.build_comfy("p", json.dumps({"1": {"inputs": {"text": "none"}}}), "http://x")
        with self.assertRaises(G.GenError):
            G.build_comfy("p", "not json", "http://x")
        done = {"abc": {"status": {"status_str": "success"}, "outputs": {"7": {"images": [{"filename": "o_00001_.png", "subfolder": "", "type": "output"}]}}}}
        self.assertEqual(G.comfy_image(done, "abc"), ("o_00001_.png", "", "output"))
        self.assertIsNone(G.comfy_image({}, "abc"))
        self.assertIsNone(G.comfy_image({"abc": {"outputs": {}}}, "abc"))
        with self.assertRaises(G.GenError):
            G.comfy_image({"abc": {"status": {"status_str": "error"}}}, "abc")

    def test_command_backends_come_from_the_file_and_the_environment(self):
        d = scratch("backends")
        f = os.path.join(d, "backends.txt")
        with open(f, "w") as fh:
            fh.write("# comment\nmine = echo hi > \"$OUT\"\n\nbad line\n")
        t = G.templates({"BEZEL_GEN_CMD_OTHER": "true"}, f)
        self.assertIn("codex", t)
        self.assertEqual(t["mine"], 'echo hi > "$OUT"')
        self.assertEqual(t["other"], "true")
        self.assertIn("codex exec", t["codex"])

    def test_a_command_backend_runs_and_the_backend_and_prompt_are_recorded(self):
        d = scratch("run")
        prompt = os.path.join(d, "p.prompt")
        with open(prompt, "w") as fh:
            fh.write("a wide frame, no text\n")
        out = os.path.join(d, "out", "x.png")
        env = {"BEZEL_GEN_CMD_COPY": 'printf "\\211PNG\\r\\n\\032\\nx" > "$OUT"; cat "$PROMPT_FILE" >> "$OUT"', "OPENAI_API_KEY": self.KEY}
        G.generate("x", backend="copy", prompt_file=prompt, out=out, env=env)
        self.assertTrue(read_bytes(out).endswith(b"a wide frame, no text\n"))
        rec = read(out + ".gen.txt")
        self.assertIn("backend: copy", rec)
        self.assertIn("a wide frame, no text", rec)
        self.assertNotIn(self.KEY, rec)
        # A command that makes nothing is an error naming its log; an unknown backend lists the known.
        env = {"BEZEL_GEN_CMD_NOTHING": "true"}
        with self.assertRaises(G.GenError) as c:
            G.generate("x", backend="nothing", prompt_file=prompt, out=os.path.join(d, "y.png"), env=env)
        self.assertIn("is not there", str(c.exception))
        with self.assertRaises(G.GenError) as c:
            G.generate("x", backend="nope", prompt_file=prompt, out=os.path.join(d, "z.png"), env={})
        self.assertIn("openrouter", str(c.exception))
        with self.assertRaises(G.GenError):
            G.generate("x", backend="openai", prompt_file=os.path.join(d, "missing.prompt"), out=out, env={})

    def serve(self, handler):
        """A fake service on 127.0.0.1 answering with `handler(path, headers) -> (status, headers, body)`."""
        import http.server
        import threading
        seen = []

        class H(http.server.BaseHTTPRequestHandler):
            def do_GET(s):
                seen.append((s.path, dict(s.headers)))
                code, hdrs, body = handler(s.path, s.headers)
                s.send_response(code)
                for k, v in hdrs.items():
                    s.send_header(k, v)
                s.send_header("Content-Length", str(len(body)))
                s.end_headers()
                s.wfile.write(body)
            do_POST = do_GET

            def log_message(s, *a):
                pass

        srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), H)
        threading.Thread(target=srv.serve_forever, daemon=True).start()
        self.addCleanup(srv.shutdown)
        self.addCleanup(srv.server_close)
        return srv.server_address[1], seen

    def test_a_redirect_does_not_carry_the_key_to_another_host(self):
        other, seen_other = self.serve(lambda p, h: (200, {}, b"ok"))
        port, seen = self.serve(lambda p, h: (302, {"Location": f"http://localhost:{other}/there"}, b""))
        got = G.http(f"http://127.0.0.1:{port}/v1/images", {"Authorization": "Bearer " + self.KEY, "Content-Type": "application/json"},
                     {"prompt": "x"}, [self.KEY])
        self.assertEqual(got, b"ok")
        self.assertEqual(seen[0][1].get("Authorization"), "Bearer " + self.KEY, "the service itself gets the key")
        self.assertEqual(len(seen_other), 1)
        self.assertNotIn("Authorization", seen_other[0][1])
        self.assertNotIn("authorization", {k.lower() for k in seen_other[0][1]})

    def test_a_redirect_to_a_file_or_plain_http_elsewhere_is_refused(self):
        for target in ("file:///etc/passwd", "http://example.invalid/x", "ftp://example.invalid/x"):
            port, _ = self.serve(lambda p, h, t=target: (302, {"Location": t}, b""))
            with self.assertRaises(G.GenError, msg=target):
                G.http(f"http://127.0.0.1:{port}/", {})

    def test_returned_links_are_fetched_only_over_https_or_from_this_machine(self):
        self.assertTrue(G.url_ok("https://cdn.example/a.png"))
        for u in ("http://127.0.0.1:1/a", "http://localhost/a", "http://[::1]:9/a"):
            self.assertTrue(G.url_ok(u), u)
        for u in ("http://cdn.example/a.png", "file:///etc/passwd", "ftp://x/a", "data:image/png;base64,AAAA", "gopher://x"):
            self.assertFalse(G.url_ok(u), u)
        # And the backend refuses before any request.
        import base64
        port, seen = self.serve(lambda p, h: (200, {}, json.dumps({"data": [{"url": "http://cdn.example/a.png"}]}).encode()))
        env = {"BEZEL_GEN_BASE_URL": f"http://127.0.0.1:{port}/v1"}
        with self.assertRaises(G.GenError) as c:
            G.images_backend(G.build_openai, "p", env)
        self.assertIn("not https", str(c.exception))
        self.assertEqual(len(seen), 1)

    def test_a_download_is_capped(self):
        port, _ = self.serve(lambda p, h: (200, {}, b"x" * 5000))
        with self.assertRaises(G.GenError) as c:
            G.http(f"http://127.0.0.1:{port}/", {}, limit=1000)
        self.assertIn("MB", str(c.exception))
        self.assertEqual(len(G.http(f"http://127.0.0.1:{port}/", {}, limit=5000)), 5000)

    def test_what_comes_back_must_be_an_image_and_is_named_by_its_type(self):
        import base64
        d = scratch("types")
        png = b"\x89PNG\r\n\x1a\n" + b"x" * 20
        webp = b"RIFF\x10\x00\x00\x00WEBPVP8 " + b"x" * 20
        self.assertEqual((R.sniff(png), R.sniff(webp), R.sniff(b"\xff\xd8\xff\xe0abc"), R.sniff(b"<svg xmlns")), ("png", "webp", "jpg", None))
        prompt = os.path.join(d, "p.prompt")
        with open(prompt, "w") as f:
            f.write("a frame, no text\n")
        for body, ext in ((png, "png"), (webp, "webp")):
            port, _ = self.serve(lambda p, h, b=body: (200, {}, json.dumps({"data": [{"b64_json": base64.b64encode(b).decode()}]}).encode()))
            env = {"BEZEL_GEN_BASE_URL": f"http://127.0.0.1:{port}/v1"}
            out = G.generate("x", backend="openai", prompt_file=prompt, out=os.path.join(d, "x.png"), env=env)
            self.assertTrue(out.endswith("." + ext), out)
            self.assertEqual(read_bytes(out), body)
        for bad in (b"<svg xmlns='http://www.w3.org/2000/svg'/>", b"push graphic-context", b"GIF89a"):
            port, _ = self.serve(lambda p, h, b=bad: (200, {}, json.dumps({"data": [{"b64_json": base64.b64encode(b).decode()}]}).encode()))
            env = {"BEZEL_GEN_BASE_URL": f"http://127.0.0.1:{port}/v1"}
            gone = os.path.join(d, "bad.png")
            with self.assertRaises(G.GenError, msg=bad):
                G.generate("x", backend="openai", prompt_file=prompt, out=gone, env=env)
            self.assertFalse(os.path.exists(gone))
        # A command that writes SVG under a .png name is refused too.
        env = {"BEZEL_GEN_CMD_SVG": 'echo "<svg/>" > "$OUT"'}
        with self.assertRaises(G.GenError):
            G.generate("x", backend="svg", prompt_file=prompt, out=os.path.join(d, "s.png"), env=env)

    def test_a_flag_without_a_value_is_usage_not_a_traceback(self):
        for script in ("gen.py", "cut.py", "sidecar.py", "sheet.py"):
            flag = {"gen.py": "--backend", "cut.py": "--out", "sidecar.py": "--game", "sheet.py": "--sizes"}[script]
            p = subprocess.run([sys.executable, "-I", os.path.join(os.path.dirname(HERE), script), "x", flag], capture_output=True, text=True)
            self.assertEqual(p.returncode, 2, script)
            self.assertNotIn("Traceback", p.stderr, script)
            self.assertIn("wants a value", p.stderr, script)

    def test_a_record_uses_the_environment_it_is_given(self):
        d = scratch("record")
        out = os.path.join(d, "x.png")
        G.record(out, "openai", "p", "", {"BEZEL_GEN_MODEL": "model-from-env"})
        self.assertIn("model: model-from-env", read(out + ".gen.txt"))

    def test_the_prompts_follow_the_rules(self):
        for f in os.listdir(R.PROMPTS):
            text = read(os.path.join(R.PROMPTS, f)).lower()
            self.assertIn("no text", text, f)
            self.assertIn("original design", text, f)
            self.assertNotIn("sega", text, f)


class Cuts(unittest.TestCase):
    def test_a_source_that_is_not_a_png_webp_or_jpeg_never_reaches_imagemagick(self):
        d = scratch("coder")
        for name, body in (("a.png", b"<svg xmlns='http://www.w3.org/2000/svg'/>"), ("b.png", b"push graphic-context\n"),
                           ("c.png", b"<?xml version='1.0'?><image/>")):
            f = os.path.join(d, name)
            with open(f, "wb") as fh:
                fh.write(body)
            with self.assertRaises(SystemExit) as c:
                C.coder(f)
            self.assertIn("not a PNG, WebP or JPEG", str(c.exception))
        f = os.path.join(d, "ok.dat")
        with open(f, "wb") as fh:
            fh.write(b"\x89PNG\r\n\x1a\nrest")
        self.assertEqual(C.coder(f), "png:" + f)
        with open(f, "wb") as fh:
            fh.write(b"RIFF\x00\x00\x00\x00WEBPrest")
        self.assertEqual(C.coder(f), "webp:" + f)
        with open(f, "wb") as fh:
            fh.write(b"\xff\xd8\xff\xe0")
        self.assertEqual(C.coder(f), "jpeg:" + f)

    def setUp(self):
        try:
            self.conv, self.ident = C.magick_cmds()
        except SystemExit:
            self.skipTest("no ImageMagick")

    def test_a_synthetic_image_is_cut_with_a_clear_window_and_glass(self):
        d = scratch("cut")
        src = os.path.join(d, "src.png")
        # 160x100: grey frame, black screen area 40..120 x 15..75, a black "sky" strip top-left.
        subprocess.run(self.conv + ["-size", "160x100", "xc:#808890", "-fill", "black", "-draw", "rectangle 40,15 119,74",
                                    "-draw", "rectangle 0,0 30,10", "png24:" + src], check=True)
        r = R.parse("source = %s\nwindow = 40,15,80,60\nradius = 6\nkey = 0,0,35,12\nt0 = 5\nt1 = 20\n" % src)
        out = os.path.join(d, "out", "f.png")
        line = C.cut(r, out, self.conv, self.ident)
        self.assertIn("window 40,15,80,60 radius 6", line)

        def alpha(x, y):
            v = subprocess.run(self.conv + [out, "-format", "%[fx:round(255*p{" + f"{x},{y}" + "}.a)]", "info:"], capture_output=True, text=True, check=True).stdout
            return int(float(v))
        self.assertEqual(alpha(80, 45), 0, "the window is clear")
        self.assertEqual(alpha(10, 50), 255, "the frame is solid")
        self.assertEqual(alpha(10, 5), 0, "black in a key area is glass")
        self.assertEqual(alpha(40, 15), 255, "the window's corner is rounded, so its square corner stays solid")
        self.assertEqual(alpha(46, 21), 0)
        # The same recipe with the source missing is a clear error.
        with self.assertRaises(SystemExit):
            C.cut(R.parse("source = %s\nwindow = 1,1,5,5\n" % os.path.join(d, "none.png")), out, self.conv, self.ident)
        # A window outside the picture is refused.
        with self.assertRaises(SystemExit):
            C.cut(R.parse("source = %s\nwindow = 100,50,80,60\n" % src), out, self.conv, self.ident)


class Sheets(unittest.TestCase):
    def test_the_contact_sheet_has_a_cell_for_every_state_and_size(self):
        cells = {(s, z): f"a-{s}-{z}.png" for s, _, _ in H.STATES for z in H.SIZES[:2]}
        cells[("idle", H.SIZES[0])] = "failed (exit 1), see a.log"
        t = H.page("Frame a", [("a.webp", "daytona", cells)], H.SIZES[:2], ["note"])
        self.assertEqual(t.count("<img"), 3)
        self.assertIn("failed (exit 1)", t)
        self.assertIn("in play", t)
        self.assertIn("daytona", t)

    def test_pictures_a_sidecar_names_are_not_frames_and_go_with_their_frame(self):
        import tempfile
        scratch = os.path.join(os.path.dirname(HERE), "..", "..", "out", "scratch")
        os.makedirs(scratch, exist_ok=True)
        with tempfile.TemporaryDirectory(dir=scratch) as d:
            for f in ("topskatr.webp", "board.png", "Lamp-Lit.PNG", "wing.webp", "top.png", "mask.png", "other.png"):
                open(os.path.join(d, f), "wb").close()
            with open(os.path.join(d, "topskatr.txt"), "w") as f:
                f.write("image = board board.png 1,2,3,4  # a comment\nimage = lit Lamp-Lit.PNG 1,2,3,4\n"
                        "wing = both wing.webp mirror\nmarquee = top.png\ngloss = mask.png\nlamp = a 1,2,3,4 #fff\n")
            self.assertEqual(H.frames_of_dir(d), ["other.png", "topskatr.webp"])
            self.assertEqual(sorted(H.files_to_stage(d, "topskatr.webp")),
                             ["Lamp-Lit.PNG", "board.png", "mask.png", "top.png", "topskatr.txt", "topskatr.webp", "wing.webp"])
            # Another frame in the folder does not take its neighbour's frame or sidecar along.
            self.assertIn("other.png", H.files_to_stage(d, "other.png"))
        # A `#` inside a file name is not a comment; a leading one is; names match in any case.
        self.assertEqual(H.sidecar_pictures("image = a Tom#1.png 1,2,3,4\n# image = b hidden.png 1,2,3,4\n"), ["Tom#1.png"])
        with tempfile.TemporaryDirectory(dir=scratch) as d:
            for f in ("f.webp", "BOARD.PNG"):
                open(os.path.join(d, f), "wb").close()
            with open(os.path.join(d, "f.txt"), "w") as f:
                f.write("image = b board.png 1,2,3,4\n")
            self.assertEqual(H.frames_of_dir(d), ["f.webp"])
            self.assertIn("BOARD.PNG", H.files_to_stage(d, "f.webp"))
            self.assertNotIn("topskatr.webp", H.files_to_stage(d, "other.png"))


if __name__ == "__main__":
    unittest.main()
