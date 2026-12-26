"""Draws a .cab.json the way the player does: faces, then lines on top.
python3 render.py FILE.cab.json full|small PX BACKGROUND OUT.png  (needs rsvg-convert)"""
import json, sys, subprocess
TONES = {'dark': ['#2b3447', '#1b2231', '#111620', '#07090e'], 'ink': ['#2a3a78', '#16204a', '#0e1630', '#0a1024']}
def svg(name, key, tones='dark', ink='#e8ecf4', extra=''):
    d = json.load(open(name))[key]; T = TONES[tones]
    o = f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 240 240" {extra}><g shape-rendering="crispEdges">'
    for f in d['faces']:
        o += f'<path fill="{T[f[0]]}" d="' + ''.join(f'M{f[i]} {f[i+1]}L{f[i+2]} {f[i+3]}L{f[i+4]} {f[i+5]}Z' for i in range(1, len(f), 6)) + '"/>'
    o += f'</g><g fill="none" stroke="{ink}" stroke-linejoin="round" stroke-linecap="round">'
    for l in d['lines']:
        w = d['widths'][l[0]]
        if w: o += f'<path stroke-width="{w}" d="M' + ' L'.join(f'{l[i]} {l[i+1]}' for i in range(1, len(l), 2)) + '"/>'
    return o + '</g></svg>'
if __name__ == '__main__':
    name, key, px, bg, out = sys.argv[1:6]
    subprocess.run(['rsvg-convert', '-w', px, '-b', bg, '-o', out, '/dev/stdin'], input=svg(name, key).encode())
