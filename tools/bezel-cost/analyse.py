import sys,glob,os,statistics
SKIP=600
def pct(v,p): return v[min(len(v)-1,int(len(v)*p/100))]
for d in sorted(glob.glob(os.path.join(sys.argv[1],"runs","*"))):
    s=[];f=[];sub={}
    p=os.path.join(d,"cost.txt")
    if not os.path.exists(p): print(os.path.basename(d),"no data"); continue
    for l in open(p):
        k,v=l.split()
        if k.startswith("s."): sub.setdefault(k[2:],[]).append(float(v))
        else: (s if k=="surround" else f).append(float(v))
    def row(x):
        x=sorted(x[SKIP:])
        if not x: return "-"
        return f"n={len(x)} min {x[0]:.2f} med {statistics.median(x):.2f} p99 {pct(x,99):.2f} max {x[-1]:.2f}"
    print(f"{os.path.basename(d):38} surround: {row(s)} | frame: {row(f)}")
    if sub:
        def med(x):
            x=sorted(x[SKIP:]); return statistics.median(x) if x else 0.0
        print(" "*38+" parts (median ms): "+"  ".join(f"{k} {med(v):.2f}" for k,v in sub.items()))
