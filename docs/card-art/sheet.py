import os, sys, re
sys.path.insert(0, os.path.dirname(__file__))
sys.argv = [sys.argv[0], sys.argv[1], sys.argv[2]]
import gen
from gen import *

OUT, REPO = sys.argv[1], sys.argv[2]
FONTS = os.path.join(REPO, "macos/BlindAndBloom/BlindAndBloom/Fonts")

TH = {
 "felt": dict(name="Felt", t1="#1f5a45", t2="#0f3328", ink="#efe8d6", dim="#a9bfb3",
   v={"k": "#1d1a14", "p": "#f6f0e1", "p2": "#ebe2cc", "c": "#3f8cff", "m": "#ef4a3c", "g": "#e8b443", "s": "#7a7260", "l": "#3fae6a",
      "st1": "#e4e7ec", "st2": "#aab2be", "st3": "#d3d8df", "st4": "#6b7482", "stk": "#1f2630", "stm": "#4a5361",
      "df": "Fraunces", "dw": "800", "hf": "Fraunces", "hw": "600", "bf": "Inter"}),
 "nights": dict(name="Vice Nights", t1="#3a1450", t2="#120a26", ink="#fff4f0", dim="#b8a6cf",
   v={"k": "#fff4f0", "p": "#2e1a52", "p2": "#21123f", "c": "#22d8c8", "m": "#ff3ea5", "g": "#ffc05c", "s": "#a08cbd", "l": "#7cf29a",
      "st1": "#6c6488", "st2": "#3d3658", "st3": "#57507a", "st4": "#a99fd0", "stk": "#fff4f0", "stm": "#cfc4ea",
      "df": "Anton", "dw": "400", "hf": "DM Sans", "hw": "600", "bf": "DM Sans"}),
 "day": dict(name="Vice Day", t1="#ffe7ee", t2="#ffd7c2", ink="#2a1b3d", dim="#7b6c86",
   v={"k": "#2a1b3d", "p": "#ffffff", "p2": "#fff6ee", "c": "#2fa9dc", "m": "#e8318a", "g": "#e0762f", "s": "#9a8ca4", "l": "#2bb673",
      "st1": "#f4f7fb", "st2": "#c3ccd8", "st3": "#e9eef5", "st4": "#8090a6", "stk": "#2a1b3d", "stm": "#5d6b80",
      "df": "Anton", "dw": "400", "hf": "DM Sans", "hw": "600", "bf": "DM Sans"}),
}


def vars_(t):
    return ";".join(f"--{k}:{v}" for k, v in TH[t]["v"].items())


HEAD = f"""<!doctype html><html><head><meta charset="utf-8"><style>
@font-face{{font-family:Fraunces;font-weight:800;src:url(file://{FONTS}/Fraunces-ExtraBold.ttf)}}
@font-face{{font-family:Fraunces;font-weight:600;src:url(file://{FONTS}/Fraunces-SemiBold.ttf)}}
@font-face{{font-family:Anton;src:url(file://{FONTS}/Anton-Regular.ttf)}}
@font-face{{font-family:'DM Sans';font-weight:400 700;src:url(file://{FONTS}/DMSans-SemiBold.ttf)}}
{CSS}
*{{box-sizing:border-box;margin:0}}
body{{font:400 14px/1.45 Inter,sans-serif;width:1820px}}
.pg{{padding:40px 54px 50px;background:radial-gradient(1400px 900px at 50% 30%,var(--t1),var(--t2));color:var(--pink)}}
h1{{font-family:var(--df);font-weight:var(--dw);font-size:40px;letter-spacing:.01em}}
.sub{{color:var(--dim);font-size:15px;margin-top:4px;max-width:1300px}}
h2{{font-family:var(--df);font-weight:var(--dw);font-size:26px;margin:38px 0 6px}}
h2 small{{font:500 14px Inter;color:var(--dim);margin-left:12px}}
.grid{{display:flex;flex-wrap:wrap;gap:14px}}
.it{{display:flex;flex-direction:column;gap:8px;width:var(--w)}}
.it svg{{filter:drop-shadow(0 10px 12px #0006)}}
.cap{{font-size:12.5px;line-height:1.4;color:var(--dim)}}.cap b{{color:var(--pink);font-size:14px;display:block}}
.cap i{{font-style:normal;color:var(--gold);font-weight:600}}
.row{{display:flex;gap:46px;align-items:flex-start}}
.lbl{{font:600 12px Inter;letter-spacing:.12em;text-transform:uppercase;color:var(--dim);margin:20px 0 10px}}
.note{{background:#00000022;border-radius:14px;padding:14px 18px;font-size:13px;color:var(--dim);max-width:520px}}
.note b{{color:var(--pink)}}
</style></head><body>"""


def uniq(html, sfx):
    html = re.sub(r'id="([^"]+)"', lambda m: f'id="{m.group(1)}-{sfx}"', html)
    return re.sub(r'url\(#([^)]+)\)', lambda m: f'url(#{m.group(1)}-{sfx})', html)


def page_vars(t):
    T = TH[t]
    return f"{vars_(t)};--t1:{T['t1']};--t2:{T['t2']};--pink:{T['ink']};--dim:{T['dim']};--gold:{T['v']['g']}"


def section_jokers():
    return ('<h2>Jokers <small>One illustration per joker. Frame colour shows rarity: chips blue common, green uncommon, red rare, spectrum legendary.</small></h2>'
            '<div class="grid">' + "".join(f'<div class="it" style="--w:140px">{joker_card(j, False)}</div>' for j in JOKERS) + '</div>')


def section_wrappers():
    enh = "".join(f'<div class="it" style="--w:196px">{task_card(*e["task"], enh=k, standalone=False)}'
                  f'<div class="cap"><b>{e["name"]}</b><i>{e["buff"]}</i><br>{e["rule"]}</div></div>' for k, e in ENH.items())
    edi = "".join(f'<div class="it" style="--w:196px">{task_card("Quarterly report", "Work · 2 of 4", 40, edi=k, standalone=False)}'
                  f'<div class="cap"><b>{e["name"]}</b><i>{e["buff"]}</i><br>{e["rule"]}</div></div>' for k, e in EDI.items())
    jk = next(j for j in JOKERS if j["id"] == "goal_getter")
    return ('<h2>Card wrappers <small>One enhancement per task card (what the card does), plus an optional edition (the foil wrapper on top). They stack.</small></h2>'
            '<div class="lbl">Enhancements · applied by Tune-Up tools or found in Wrapped packs</div>'
            f'<div class="grid" style="gap:18px">{enh}</div>'
            '<div class="lbl">Editions · wrappers for tasks or jokers</div>'
            f'<div class="grid" style="gap:18px">{edi}'
            f'<div class="it" style="--w:196px">{joker_card(jk, False, edition="prism")}<div class="cap"><b>On a joker</b>Goal Getter in a Prism wrapper: x1.5 then x1.5 again.</div></div></div>')


def section_packs():
    packs = "".join(f'<div class="it" style="--w:150px">{pack(k, "normal", False)}<div class="cap"><b>{P["name"]}</b>{P["rule"]}</div></div>'
                    for k, P in PACKS.items())
    sizes = "".join(f'<div style="transform:scale({sc});transform-origin:bottom center">{pack("jester", s, False)}</div>'
                    for s, sc in (("normal", .82), ("jumbo", 1), ("mega", 1.15)))
    tools = "".join(f'<div class="it" style="--w:92px">{tool_card(n, k, l, False)}</div>' for n, k, l in TOOLS)
    areas = "".join(f'<div class="it" style="--w:92px">{area_card(a, False)}</div>' for a in AREAS)
    after = "".join(f'<div class="it" style="--w:92px">{after_card(n, k, l, False)}</div>' for n, k, l in AFTER)
    return ('<h2>Booster packs <small>The Shop stocks 2 random packs each restock, next to the jokers.</small></h2>'
            f'<div class="row"><div class="grid" style="gap:22px">{packs}</div>'
            f'<div><div class="lbl" style="margin-top:0">Three sizes</div><div style="display:flex;gap:30px;align-items:flex-end;height:220px">{sizes}</div>'
            '<div class="cap" style="margin-top:8px;max-width:420px">Normal $4 pick 1 of 3 · Jumbo $6 pick 1 of 5 · Mega $8 pick 2 of 5 (Jester packs show one fewer card).</div></div></div>'
            '<div class="row" style="gap:40px">'
            f'<div><div class="lbl">Tune-Up pack · tools that buff one task card</div><div class="grid" style="gap:10px;max-width:820px">{tools}</div></div>'
            f'<div><div class="lbl">Almanac pack · area pages</div><div class="grid" style="gap:10px;max-width:320px">{areas}</div></div>'
            f'<div><div class="lbl">After Hours pack</div><div class="grid" style="gap:10px;max-width:210px">{after}</div></div></div>')


def full(t):
    T = TH[t]
    return (HEAD + f'<div class="pg" style="{page_vars(t)}"><h1>Jokers, wrappers and booster packs</h1>'
            f'<div class="sub">Concept art for Blind &amp; Bloom · {T["name"]} theme. Every piece is an SVG coloured by the theme\'s variables, so the same files re-tint for Felt, Vice Nights and Vice Day. Not in the app yet.</div>'
            + uniq(section_jokers() + section_wrappers() + section_packs(), t) + '</div></body></html>')


def themes():
    picks = ["early_bird", "night_owl", "iron_body", "momentum", "jackpot", "midas"]
    rows = ""
    for t in TH:
        js = "".join(f'<div class="it" style="--w:140px">{joker_card(j, False)}</div>' for j in JOKERS if j["id"] in picks)
        rows += uniq(f'<div class="pg" style="{page_vars(t)};padding:26px 40px"><h2 style="margin:0 0 14px">{TH[t]["name"]}</h2>'
                 f'<div class="grid" style="align-items:flex-start;gap:16px">{js}'
                 f'<div class="it" style="--w:120px">{task_card(*ENH["steel"]["task"], enh="steel", standalone=False)}</div>'
                 f'<div class="it" style="--w:120px">{task_card(*ENH["heat"]["task"], enh="heat", edi="holo", standalone=False)}</div>'
                 f'<div class="it" style="--w:120px">{pack("tuneup", "normal", False)}</div>'
                 f'<div class="it" style="--w:120px">{pack("afterhours", "normal", False)}</div></div></div>', t)
    return HEAD.replace("width:1820px", "width:1660px") + rows + "</body></html>"


os.makedirs(OUT, exist_ok=True)
for t in TH:
    open(f"{OUT}/sheet-{t}.html", "w").write(full(t))
open(f"{OUT}/themes.html", "w").write(themes())
print("sheets ok")
