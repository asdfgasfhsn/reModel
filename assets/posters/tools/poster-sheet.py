#!/usr/bin/env python3
"""poster-sheet.py LOOK DIR OUT.html : one self-contained page of every poster of a look (default or ink) with its
title set as text from assets/posters/titles.json and the cuts in assets/posters/fonts, at three tile sizes and large.
Standard library only. The page is for checking: tile legibility, twins, and the family as a whole."""
import base64, html, json, os, sys
look, d, out = sys.argv[1], sys.argv[2].rstrip("/"), sys.argv[3]
root = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
T = json.load(open(os.path.join(root, "titles.json")))
P = json.load(open(os.path.join(root, "posters.json")))["games"]
b64 = lambda p: base64.b64encode(open(p, "rb").read()).decode()
fonts = "".join(f"@font-face{{font-family:'{c['family']}';src:url(data:font/ttf;base64,{b64(os.path.join(root, 'fonts', c['file']))})}}" for c in T["cuts"].values())
css = """
body{margin:0;background:#04060b;color:#e8ecf4;font:16px/1.5 system-ui,sans-serif}
main{max-width:1500px;margin:0 auto;padding:24px 32px 80px}
h1{font-size:24px;margin:0 0 4px}h2{font-size:18px;margin:36px 0 10px;padding-top:16px;border-top:1px solid #1c2433}
p{color:#93a0b5;margin:4px 0;max-width:75ch}
.row{display:flex;flex-wrap:wrap;gap:8px}
.poster{position:relative;aspect-ratio:2/3;container-type:inline-size;overflow:hidden;background:#000;border-radius:3px;flex:none}
.poster img{position:absolute;inset:0;width:100%;height:100%;object-fit:cover;display:block}
.ttl{position:absolute;margin:0;line-height:.94;white-space:nowrap;font-size:calc(var(--fs,10)*1cqw)}
.ttl span{display:block}
.default::after{content:"";position:absolute;left:0;right:0;bottom:0;height:27%;background:linear-gradient(transparent,rgba(0,0,0,.72) 32%,rgba(0,0,0,.9))}
.default .ttl{left:6cqw;right:6cqw;bottom:6cqw;color:#f4f6fa;z-index:1;text-shadow:0 0 1.5cqw #000}
.default .ttl::before{content:"";display:block;width:14cqw;height:1.4cqw;background:var(--accent);margin-bottom:2.6cqw}
.ink .ttl{left:7cqw;right:7cqw;color:var(--ink);text-transform:uppercase;line-height:.9;letter-spacing:.01em}
.ink.top .ttl{top:6.5cqw}.ink.bottom .ttl{bottom:6.5cqw}
.grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(220px,1fr));gap:14px}
.grid figure{margin:0}.grid figcaption{font-size:13px;color:#93a0b5;margin-top:4px}
@media (max-width:700px){main{padding:16px 12px 60px}.grid{grid-template-columns:repeat(2,1fr)}}
"""
def poster(g, w=None):
    t = T["games"][g]; p = os.path.join(d, g + ".webp")
    if not os.path.exists(p): return ""
    style = f"width:{w}px;" if w else ""
    if look == "default":
        cut = T["cuts"][t["kind"]]; cls = "default"; style += f"--accent:{t['accent']}"; lines = t["lines"]; fit, maxh = 0.86, 0.27
    else:
        cut = T["cuts"]["ink"]; i = t["ink"]; cls = "ink " + i["where"]; style += f"--ink:{i['colour']}"; lines = i["lines"]; fit, maxh = 0.8, 0.2
    spans = "".join(f"<span>{html.escape(l)}</span>" for l in lines)
    return (f'<div class="poster {cls}" style="{style}"><img data-i="{g}" alt="{html.escape(t["title"])}">'
            f'<p class="ttl" data-fit="{fit}" data-maxh="{maxh}" style="font-family:\'{cut["family"]}\';letter-spacing:{cut.get("tracking", "0")}">{spans}</p></div>')
ids = [g for g in T["games"] if os.path.exists(os.path.join(d, g + ".webp"))]
im = {g: "data:image/webp;base64," + b64(os.path.join(d, g + ".webp")) for g in ids}
rows = "".join(f'<h2>Tiles {w} px wide</h2><div class="row">' + "".join(poster(g, w) for g in ids) + "</div>" for w in (80, 110, 160))
grid = '<h2>Large</h2><div class="grid">' + "".join(f'<figure>{poster(g)}<figcaption>{html.escape(T["games"][g]["title"])}: {html.escape(P[g].get(look, {}).get("idea", ""))}</figcaption></figure>' for g in ids) + "</div>"
js = """
const IM=%s;document.querySelectorAll('img[data-i]').forEach(i=>i.src=IM[i.dataset.i]);
function fit(){document.querySelectorAll('.ttl').forEach(t=>{const w=t.closest('.poster').clientWidth;if(!w)return;
 t.style.setProperty('--fs',10);let tw=0;t.querySelectorAll('span').forEach(s=>{const r=document.createRange();r.selectNodeContents(s);tw=Math.max(tw,r.getBoundingClientRect().width)});
 const n=t.querySelectorAll('span').length;t.style.setProperty('--fs',Math.min(10*t.dataset.fit*w/tw,t.dataset.maxh*100/(n*0.94)).toFixed(2))})}
document.fonts.ready.then(fit);addEventListener('resize',fit);
""" % json.dumps(im)
page = (f'<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Posters: {look}</title><style>{fonts}{css}</style></head>'
        f'<body><main><h1>Posters, {look} look: {len(ids)} of {len(T["games"])}</h1><p>Titles are text set over the art. Check each size: can you name the game, and do any two look alike?</p>{rows}{grid}</main><script>{js}</script></body></html>')
open(out, "w").write(page); print(out, len(ids), "posters", len(page) // 1024, "KiB")
