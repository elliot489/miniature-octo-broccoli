import os, sys, json
HERE = os.path.dirname(os.path.abspath(__file__)); REPO = os.path.abspath(os.path.join(HERE, "../.."))
sys.argv = [sys.argv[0], "/tmp/card-art-sheets", REPO]
sys.path.insert(0, HERE)
import gen
from gen import cls, ART, ICON, pack, PACKS, SIZE, CSS
from sheet import TH, vars_, FONTS
out = os.path.join(REPO, "macos/BlindAndBloom/BlindAndBloom/Art")
jobs = []
for t in TH:
    for jid in ART:
        jobs.append((f"jk-{jid}-{t}", t, gen.svg(100, 100, cls(ART[jid]), False), 2.4))
    for k in ["steel","gold","glass","stone","lucky","wild","bonus","heat","ghost","echo","letgo","double"]:
        jobs.append((f"ic-{k}-{t}", t, gen.svg(40, 40, cls(ICON[k]), False), 2.4))
    for k in PACKS:
        for s in SIZE:
            jobs.append((f"pk-{k}-{s}-{t}", t, gen.uniq(pack(k, s, False), f"{k}{s}") if hasattr(gen,'uniq') else pack(k, s, False), 3))
head = f"""<!doctype html><html><head><meta charset=utf-8><style>
@font-face{{font-family:Fraunces;font-weight:800;src:url(file://{FONTS}/Fraunces-ExtraBold.ttf)}}
@font-face{{font-family:Fraunces;font-weight:600;src:url(file://{FONTS}/Fraunces-SemiBold.ttf)}}
@font-face{{font-family:Anton;src:url(file://{FONTS}/Anton-Regular.ttf)}}
@font-face{{font-family:'DM Sans';font-weight:400 700;src:url(file://{FONTS}/DMSans-SemiBold.ttf)}}
{CSS} body{{margin:0;background:transparent}} .w{{display:inline-block;line-height:0}}</style></head><body>"""
os.makedirs("/tmp/appart", exist_ok=True)
man = []
for name, t, svg, sc in jobs:
    html = head + f'<div class="w" id="w" style="{vars_(t)}">{svg}</div></body></html>'
    open(f"/tmp/appart/{name}.html", "w").write(html)
    man.append([name, sc])
json.dump(man, open("/tmp/appart/manifest.json", "w"))
print(len(man))
