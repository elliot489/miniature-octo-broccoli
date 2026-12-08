import json, os, re, random, sys
sys.path.insert(0, os.path.dirname(__file__))
from art import ART, AREA_ART, ICON, star

OUT = sys.argv[1]
REPO = sys.argv[2]
JOKERS = json.load(open(os.path.join(REPO, "seed/jokers.json")))

CSS = """
.j-o{stroke:var(--k,#1d1a14);stroke-width:2.6;stroke-linejoin:round;stroke-linecap:round}
.j-thin{stroke-width:1.7}
.j-k{fill:var(--k,#1d1a14)}.j-p{fill:var(--p,#f6f0e1)}.j-c{fill:var(--c,#3f8cff)}.j-m{fill:var(--m,#ef4a3c)}
.j-g{fill:var(--g,#e8b443)}.j-s{fill:var(--s,#7a7260)}.j-l{fill:var(--l,#3fae6a)}.j-n{fill:none}
.j-stl{fill:var(--st2,#aab2be)}.j-rock{fill:#9a958c}
.j-hl{fill:none;stroke:var(--p,#f6f0e1);stroke-width:3;stroke-linecap:round;opacity:.7}
.j-rg{stroke:var(--g,#e8b443);stroke-width:3;stroke-linecap:round}
.j-hd{fill:none;stroke:var(--k,#1d1a14);stroke-width:4.5;stroke-linecap:round}
.j-sg{fill:none;stroke:var(--g,#e8b443);stroke-width:2.4}
.j-sm{fill:none;stroke:var(--m,#ef4a3c);stroke-width:2.8;stroke-linecap:round;stroke-linejoin:round}
.j-sp{fill:none;stroke:var(--p,#f6f0e1);stroke-width:3;stroke-linecap:round}
.j-dash{fill:none;stroke:var(--g,#e8b443);stroke-width:2.2;stroke-dasharray:3 4;stroke-linecap:round}
.j-dashp{fill:none;stroke:var(--p,#f6f0e1);stroke-width:3;stroke-dasharray:4 3.2}
.j-tx{text-anchor:middle;font-family:var(--bf,Inter),sans-serif;font-weight:700}
.j-dsp{font-family:var(--df,Fraunces),serif;font-weight:var(--dw,800)}
.j-st{stroke:var(--k,#1d1a14);stroke-width:1.2;paint-order:stroke}
.j-ink{fill:var(--k,#1d1a14)}.j-mut{fill:var(--s,#7a7260)}
.j-nm{font-family:var(--df,Fraunces),serif;font-weight:var(--dw,800);text-anchor:middle}
.j-bd{font-family:var(--bf,Inter),sans-serif;text-anchor:middle}
"""


def cls(s):
    return re.sub(r'class="([^"]*)"', lambda m: 'class="' + " ".join(t if t.startswith("j-") else "j-" + t for t in m.group(1).split()) + '"', s)


def svg(w, h, body, standalone=True):
    style = f"<style>{CSS}</style>" if standalone else ""
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}">'
            f'{style}{body}</svg>')


RARITY = {"common": "var(--c,#3f8cff)", "uncommon": "var(--l,#3fae6a)", "rare": "var(--m,#ef4a3c)",
          "legendary": "url(#leg)"}
LEG_GRAD = ('<linearGradient id="leg" x1="0" y1="0" x2="1" y2="1"><stop offset="0" style="stop-color:var(--c,#3f8cff)"/>'
            '<stop offset=".35" style="stop-color:var(--l,#3fae6a)"/><stop offset=".65" style="stop-color:var(--g,#e8b443)"/>'
            '<stop offset="1" style="stop-color:var(--m,#ef4a3c)"/></linearGradient>')

FB = {"c": "#3f8cff", "m": "#ef4a3c", "g": "#e8b443"}
TOKEN = re.compile(r"((?:\+|x)[\d.]+ (?:Mult|Chips)|\+\d+ coin)")


def rich_lines(desc, width=27):
    units = []
    for part in TOKEN.split(desc):
        if not part:
            continue
        if TOKEN.fullmatch(part):
            units.append((part, "c" if "Chips" in part else "g" if "coin" in part else "m"))
        else:
            units += [(w, None) for w in part.split()]
    lines, cur, n = [], [], 0
    for u in units:
        if cur and n + len(u[0]) + 1 > width:
            lines.append(cur); cur, n = [], 0
        cur.append(u); n += len(u[0]) + 1
    if cur:
        lines.append(cur)
    return lines


def tspans(line):
    out = []
    for t, c in line:
        t = t.replace("&", "&amp;").replace("<", "&lt;")
        if c:
            out.append(f'<tspan style="fill:var(--{c},{FB[c]});font-weight:700">{t}</tspan>')
        else:
            out.append(t)
    return " ".join(out)


def window_rays(jid, x, y, w, h, color):
    cx, cy = x + w / 2, y + h / 2
    import math
    wedges = []
    for i in range(0, 24, 2):
        a0, a1 = math.radians(i * 15), math.radians((i + 1) * 15)
        R = 120
        wedges.append(f'M{cx} {cy} L{cx + R * math.cos(a0):.1f} {cy + R * math.sin(a0):.1f} '
                      f'L{cx + R * math.cos(a1):.1f} {cy + R * math.sin(a1):.1f}Z')
    return (f'<clipPath id="w-{jid}"><rect x="{x}" y="{y}" width="{w}" height="{h}" rx="6"/></clipPath>'
            f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="6" style="fill:var(--p2,#ebe2cc)"/>'
            f'<path d="{" ".join(wedges)}" clip-path="url(#w-{jid})" style="fill:{color};opacity:.13"/>'
            f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="6" style="fill:none;stroke:var(--k,#1d1a14);stroke-opacity:.18"/>')


def joker_card(j, standalone=True, edition=None):
    rc = RARITY[j["rarity"]]
    lines = rich_lines(j["description"])
    desc = "".join(f'<text x="70" y="{151 + i * 11}" class="bd" font-size="8.6" style="fill:var(--s,#7a7260)">{tspans(l)}</text>'
                   for i, l in enumerate(lines))
    body = (f'<defs>{LEG_GRAD}</defs>'
            f'<rect x="1" y="1" width="138" height="194" rx="11" style="fill:var(--p,#f6f0e1);stroke:var(--k,#1d1a14);stroke-opacity:.14"/>'
            f'<rect x="5" y="5" width="130" height="186" rx="8" style="fill:none;stroke:{rc};stroke-width:1.6"/>'
            + window_rays(j["id"], 11, 11, 118, 106, rc) +
            f'<g transform="translate(20 14)">{cls(ART[j["id"]])}</g>'
            f'<text x="70" y="136" class="nm" font-size="{15 if len(j["name"]) < 14 else 13.2}" style="fill:var(--k,#1d1a14)">{j["name"]}</text>'
            + desc +
            f'<text x="70" y="183" class="bd" font-size="6.8" letter-spacing="1.4" style="fill:{rc};font-weight:700">'
            f'{j["rarity"].upper()} · ${j["price"]}</text>')
    body = cls(body)
    if edition:
        body += edition_overlay(edition, 140, 196, 11)
    return svg(140, 196, body, standalone)


def art_only(jid, standalone=True):
    return svg(100, 100, cls(ART[jid]), standalone)


# ---------- task cards with enhancements / editions ----------
ENH = {
    "steel": dict(name="Steel", buff="+N Mult on set N", tool="Anvil",
                  rule="For repeatable tasks like 5 sets of pull-ups. The card stays in your hand after each play until every set is logged. Set 1 adds +1 Mult, set 2 adds +2, and so on. Logging every set on the same day pays +$1.",
                  task=("Pull-ups", "Health · 5 sets", 15)),
    "gold": dict(name="Gold", buff="+$2 when played", tool="Gilding",
                 rule="+$2 every time you play it. Best on chores you keep putting off.",
                 task=("Tax return", "Home · due Fri", 40)),
    "glass": dict(name="Glass", buff="x2 Mult, breaks if late", tool="Kiln",
                  rule="x2 Mult. If you play it after its due date it shatters: the card still scores, but the Glass is gone. Needs a task with a due date.",
                  task=("Book dentist", "Health · due Thu", 10)),
    "stone": dict(name="Stone", buff="Flat +50 Chips", tool="Quarry",
                  rule="Always scores +50 Chips whatever its effort, but no jokers trigger on it. For dull admin that would otherwise score nothing.",
                  task=("File receipts", "Work", 50)),
    "lucky": dict(name="Lucky", buff="1 in 4: +10 Mult", tool="Clover",
                  rule="1 in 4 chance of +10 Mult and 1 in 8 chance of +$5 each time you play it.",
                  task=("Call Gran", "Social", 20)),
    "wild": dict(name="Wild", buff="Counts as every area", tool="Chameleon",
                 rule="Counts as every area at once, so Iron Body, Scholar, Hustler and the other area jokers all trigger on it.",
                 task=("Weekly review", "Focus", 30)),
    "bonus": dict(name="Bonus", buff="+30 Chips", tool="Chip Stack",
                  rule="+30 Chips on top of its usual score. Simple and stackable with an edition.",
                  task=("Read 20 pages", "Learning", 20)),
    "heat": dict(name="Heat", buff="+4 Mult, heats up daily", tool="Spark",
                 rule="+4 Mult, plus +1 more per day of your current blind streak (up to +8). Losing the streak cools it back to +4.",
                 task=("Run 5k", "Health · repeats daily", 30)),
}
EDI = {
    "foil": dict(name="Foil", buff="+50 Chips", rule="A silver wrapper. +50 Chips. Fits on a task or a joker."),
    "holo": dict(name="Holo", buff="+10 Mult", rule="A pink shimmer wrapper. +10 Mult. Fits on a task or a joker."),
    "prism": dict(name="Prism", buff="x1.5 Mult", rule="A full-spectrum wrapper. x1.5 Mult. Fits on a task or a joker."),
    "ghost": dict(name="Ghost", buff="Takes no slot", rule="Colours invert. On a joker it takes no joker slot; on a task it doesn't count toward your hand size."),
}

STRIP = {"steel": "var(--k,#1d1a14)", "gold": "#b07a12", "glass": "var(--c,#3f8cff)", "stone": "#5e5951",
         "lucky": "var(--l,#3fae6a)", "wild": "url(#wildg)", "bonus": "var(--c,#3f8cff)", "heat": "var(--m,#ef4a3c)",
         "foil": "#7f93b3", "holo": "var(--m,#ef4a3c)", "prism": "url(#prismg)", "ghost": "var(--k,#1d1a14)"}

GRADS = ('<linearGradient id="wildg" x1="0" x2="1"><stop offset="0" style="stop-color:var(--c,#3f8cff)"/><stop offset=".33" style="stop-color:var(--l,#3fae6a)"/>'
         '<stop offset=".66" style="stop-color:var(--g,#e8b443)"/><stop offset="1" style="stop-color:var(--m,#ef4a3c)"/></linearGradient>'
         '<linearGradient id="prismg" x1="0" x2="1"><stop offset="0" stop-color="#5b8cff"/><stop offset=".33" stop-color="#3fd6b0"/>'
         '<stop offset=".66" stop-color="#ffcf4a"/><stop offset="1" stop-color="#ff4f9a"/></linearGradient>')


def edition_overlay(kind, w, h, r):
    uid = f"{kind}{w}"
    if kind == "foil":
        return (f'<defs><pattern id="fo{uid}" width="18" height="18" patternUnits="userSpaceOnUse" patternTransform="rotate(35)">'
                f'<rect width="9" height="18" fill="#cfe1ff"/><rect x="9" width="9" height="18" fill="#ffffff"/></pattern>'
                f'<linearGradient id="fs{uid}" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#fff" stop-opacity="0"/>'
                f'<stop offset=".45" stop-color="#fff" stop-opacity=".75"/><stop offset=".55" stop-color="#9fc0ff" stop-opacity=".6"/>'
                f'<stop offset="1" stop-color="#fff" stop-opacity="0"/></linearGradient></defs>'
                f'<rect x="1" y="1" width="{w-2}" height="{h-2}" rx="{r}" fill="url(#fo{uid})" opacity=".28"/>'
                f'<rect x="1" y="1" width="{w-2}" height="{h-2}" rx="{r}" fill="url(#fs{uid})" opacity=".55"/>'
                f'<rect x="2" y="2" width="{w-4}" height="{h-4}" rx="{r-1}" fill="none" stroke="#b9c8e0" stroke-width="3"/>')
    if kind == "holo":
        return (f'<defs><pattern id="ho{uid}" width="7" height="7" patternUnits="userSpaceOnUse"><circle cx="3.5" cy="3.5" r="1.3" fill="#ff7ab8"/></pattern>'
                f'<radialGradient id="hr{uid}" cx=".3" cy=".25" r=".9"><stop offset="0" stop-color="#ff9ad0" stop-opacity=".55"/>'
                f'<stop offset=".5" stop-color="#ff4f7a" stop-opacity=".18"/><stop offset="1" stop-color="#ff9ad0" stop-opacity=".45"/></radialGradient></defs>'
                f'<rect x="1" y="1" width="{w-2}" height="{h-2}" rx="{r}" fill="url(#hr{uid})"/>'
                f'<rect x="1" y="1" width="{w-2}" height="{h-2}" rx="{r}" fill="url(#ho{uid})" opacity=".35"/>'
                f'<rect x="2" y="2" width="{w-4}" height="{h-4}" rx="{r-1}" fill="none" stroke="#ff6fae" stroke-width="3"/>')
    if kind == "prism":
        return (f'<defs><linearGradient id="pr{uid}" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#5b8cff"/>'
                f'<stop offset=".25" stop-color="#3fd6b0"/><stop offset=".5" stop-color="#ffcf4a"/><stop offset=".75" stop-color="#ff7a45"/>'
                f'<stop offset="1" stop-color="#ff4f9a"/></linearGradient></defs>'
                f'<rect x="1" y="1" width="{w-2}" height="{h-2}" rx="{r}" fill="url(#pr{uid})" opacity=".34"/>'
                f'<path d="M{w*.15} 0 L{w*.45} 0 L{w*.05} {h} L-{w*.25} {h}Z" fill="#fff" opacity=".22"/>'
                f'<rect x="2" y="2" width="{w-4}" height="{h-4}" rx="{r-1}" fill="none" stroke="url(#pr{uid})" stroke-width="3.5"/>')
    return ""


def task_card(title, meta, chips, enh=None, edi=None, standalone=True, w=120, h=168):
    p = "var(--p,#f6f0e1)"; ink = "var(--k,#1d1a14)"; mut = "var(--s,#7a7260)"; chc = "var(--c,#3f8cff)"
    bg, extra, wm, top = f'<rect x="1" y="1" width="{w-2}" height="{h-2}" rx="10" style="fill:{p};stroke:{ink};stroke-opacity:.14"/>', "", "", ""
    key = enh or edi
    if enh == "steel":
        bg = ('<defs><linearGradient id="stg" x1="0" y1="0" x2="1" y2="1"><stop offset="0" style="stop-color:var(--st1,#e4e7ec)"/>'
              '<stop offset=".5" style="stop-color:var(--st2,#aab2be)"/><stop offset="1" style="stop-color:var(--st3,#d3d8df)"/></linearGradient></defs>'
              f'<rect x="1" y="1" width="{w-2}" height="{h-2}" rx="10" fill="url(#stg)" style="stroke:var(--st4,#6b7482);stroke-width:1.5"/>'
              + "".join(f'<line x1="6" x2="{w-6}" y1="{y}" y2="{y}" stroke="#fff" stroke-opacity=".16"/>' for y in range(8, h - 4, 4))
              + "".join(f'<circle cx="{x}" cy="{y}" r="2.6" style="fill:var(--st3,#d3d8df);stroke:var(--st4,#6b7482)"/>'
                        for x in (9, w - 9) for y in (9, h - 9)))
        ink = "var(--stk,#1f2630)"; mut = "var(--stm,#4a5361)"
        extra = ("".join(f'<circle cx="{w/2 - 26 + i*13}" cy="92" r="4.6" style="fill:{"var(--m,#ef4a3c)" if i < 3 else "none"};stroke:{ink};stroke-width:1.4"/>'
                         for i in range(5))
                 + f'<text x="{w/2}" y="80" class="j-bd" font-size="7" letter-spacing="1.2" style="fill:{mut};font-weight:700">SET 3 OF 5 · +3 MULT</text>')
    elif enh == "gold":
        bg = ('<defs><linearGradient id="gog" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#fde9a8"/><stop offset=".5" stop-color="#e8b443"/>'
              '<stop offset="1" stop-color="#c48a22"/></linearGradient></defs>'
              f'<rect x="1" y="1" width="{w-2}" height="{h-2}" rx="10" fill="url(#gog)" stroke="#9a6b12" stroke-width="1.5"/>'
              f'<rect x="6" y="6" width="{w-12}" height="{h-12}" rx="7" fill="none" stroke="#fff3c4" stroke-opacity=".8"/>'
              f'<rect x="9" y="9" width="{w-18}" height="{h-18}" rx="5" fill="none" stroke="#9a6b12" stroke-opacity=".5"/>')
        ink = "#3a2600"; mut = "#6b4a0c"; chc = "#7a4d00"
    elif enh == "glass":
        bg = (f'<rect x="1" y="1" width="{w-2}" height="{h-2}" rx="10" style="fill:{p};fill-opacity:.68;stroke:{ink};stroke-opacity:.4;stroke-width:1.4"/>'
              f'<path d="M14 1 L40 1 L4 70 L1 70 L1 30Z" fill="#fff" opacity=".28"/><path d="M52 1 L60 1 L18 100 L10 100Z" fill="#fff" opacity=".22"/>'
              f'<path d="M{w-1} {h-40} L{w-18} {h-30} L{w-24} {h-14} M{w-18} {h-30} L{w-6} {h-18}" fill="none" stroke="#fff" stroke-opacity=".7" stroke-width="1.1"/>')
    elif enh == "stone":
        rnd = random.Random(4)
        bg = ('<defs><linearGradient id="sng" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#b4afa5"/><stop offset="1" stop-color="#77726a"/></linearGradient></defs>'
              f'<rect x="1" y="1" width="{w-2}" height="{h-2}" rx="10" fill="url(#sng)" stroke="#4e4a44" stroke-width="1.5"/>'
              + "".join(f'<circle cx="{rnd.uniform(6,w-6):.1f}" cy="{rnd.uniform(6,h-6):.1f}" r="{rnd.uniform(.6,2):.1f}" fill="{rnd.choice(["#5e5951","#d6d1c7","#8a857c"])}" opacity=".7"/>' for _ in range(70))
              + f'<path d="M12 60 L30 66 L36 80 M{w-10} 30 L{w-30} 40" fill="none" stroke="#4e4a44" stroke-opacity=".5"/>')
        ink = "#24211c"; mut = "#3d3a34"; chc = "#24211c"
    elif enh == "lucky":
        rnd = random.Random(2)
        bg += (f'<rect x="4" y="4" width="{w-8}" height="{h-8}" rx="8" style="fill:none;stroke:var(--l,#3fae6a);stroke-width:2.5;stroke-dasharray:6 4"/>')
    elif enh == "wild":
        bg += ('<path d="M1 30 V11 Q1 1 11 1 H30Z" style="fill:var(--c,#3f8cff)"/>'
               f'<path d="M{w-30} 1 H{w-11} Q{w-1} 1 {w-1} 11 V30Z" style="fill:var(--m,#ef4a3c)"/>'
               f'<path d="M{w-1} {h-30} V{h-11} Q{w-1} {h-1} {w-11} {h-1} H{w-30}Z" style="fill:var(--g,#e8b443)"/>'
               f'<path d="M30 {h-1} H11 Q1 {h-1} 1 {h-11} V{h-30}Z" style="fill:var(--l,#3fae6a)"/>')
    elif enh == "bonus":
        bg += (f'<path d="M{w-1} 11 Q{w-1} 1 {w-11} 1 H{w-16} V{h-1} H{w-11} Q{w-1} {h-1} {w-1} {h-11}Z" style="fill:var(--c,#3f8cff)"/>'
               + "".join(f'<circle cx="{w-8.5}" cy="{y}" r="2.2" style="fill:var(--p,#f6f0e1)"/>' for y in range(16, h - 8, 14)))
    elif enh == "heat":
        bg = ('<defs><linearGradient id="htg" x1="0" y1="0" x2="0" y2="1"><stop offset=".35" style="stop-color:var(--p,#f6f0e1)"/>'
              '<stop offset="1" style="stop-color:var(--m,#ef4a3c);stop-opacity:.55"/></linearGradient></defs>'
              f'<rect x="1" y="1" width="{w-2}" height="{h-2}" rx="10" fill="url(#htg)" style="stroke:var(--m,#ef4a3c);stroke-width:1.5"/>')
    if enh == "steel":
        top = f'<g transform="translate({w-30} 6) scale(.6)">{cls(ICON[enh])}</g>'
    if enh and enh in ICON and enh != "steel":
        wm = f'<g transform="translate({w/2-32} 30) scale(1.6)" opacity="{".22" if enh in ("steel","stone","gold") else ".2"}">{cls(ICON[enh])}</g>'
        top = f'<g transform="translate({w-(44 if enh=="bonus" else 30)} 6) scale(.6)">{cls(ICON[enh])}</g>'
    chip_txt = str(chips)
    sub = "CHIPS"
    if enh == "bonus":
        sub = "CHIPS +30"
    body = (f'<defs>{GRADS}</defs>' + bg + wm + top + extra +
            f'<text x="12" y="31" style="font-family:var(--df,Fraunces),serif;font-weight:var(--dw,800);font-size:24px;fill:{chc}">{chip_txt}</text>'
            f'<text x="12" y="41" style="font-family:var(--bf,Inter),sans-serif;font-weight:600;font-size:6.5px;letter-spacing:.9px;fill:{mut}">{sub}</text>'
            f'<text x="12" y="118" style="font-family:var(--hf,Fraunces),serif;font-weight:var(--hw,600);font-size:13px;fill:{ink}">{title}</text>'
            f'<text x="12" y="131" style="font-family:var(--bf,Inter),sans-serif;font-size:8px;fill:{mut}">{meta}</text>')
    if key:
        label = (ENH.get(key) or EDI.get(key))["name"].upper() + " · " + (ENH.get(key) or EDI.get(key))["buff"]
        body += (f'<rect x="8" y="{h-30}" width="{w-16}" height="20" rx="6" style="fill:{STRIP[key]}"/>'
                 f'<text x="{w/2}" y="{h-16.8}" class="j-bd" style="font-size:6.9px;font-weight:700;letter-spacing:.2px;fill:{"var(--p,#f6f0e1)" if key in ("steel","ghost") else "#fff"}">{label}</text>')
    if edi:
        body += edition_overlay(edi, w, h, 10)
    if edi == "ghost":
        body = (f'<g style="filter:invert(1) hue-rotate(180deg)">{body}</g>'
                f'<rect x="1" y="1" width="{w-2}" height="{h-2}" rx="10" style="fill:none;stroke:var(--k,#1d1a14);stroke-width:2;stroke-dasharray:5 4"/>')
    return svg(w, h, body, standalone)


# ---------- booster packs ----------
EMB = {
    "jester": ('<g transform="rotate(-22 50 96)"><rect x="34" y="28" width="32" height="46" rx="4" class="o c"/></g>'
               '<g transform="rotate(22 50 96)"><rect x="34" y="28" width="32" height="46" rx="4" class="o m"/></g>'
               '<rect x="34" y="22" width="32" height="46" rx="4" class="o p"/>' + star(50, 45, 11, "g")),
    "tuneup": ('<path d="M18 52 H74 Q74 62 64 64 L60 72 H72 V82 H30 V72 H42 L38 64 Q26 62 18 52Z" class="o stl"/>'
               '<path d="M74 52 Q90 52 92 44 H74Z" class="o stl"/>'
               '<g transform="rotate(35 52 30)"><rect x="49" y="18" width="6" height="40" rx="2" class="o g"/>'
               '<rect x="38" y="10" width="28" height="12" rx="2" class="o k"/></g>' + star(22, 26, 6, "g")),
    "almanac": ('<rect x="20" y="20" width="60" height="64" rx="5" class="o p"/><rect x="20" y="20" width="60" height="16" rx="5" class="o c"/>'
                '<path d="M34 14 V26 M66 14 V26" class="hd"/>'
                '<path d="M50 78 V48 M38 60 L50 47 L62 60" class="sm" style="stroke-width:5"/>'),
    "wrapped": ('<rect x="18" y="42" width="64" height="44" rx="3" class="o g"/><rect x="14" y="32" width="72" height="14" rx="3" class="o g"/>'
                '<rect x="45" y="32" width="10" height="54" class="o m"/>'
                '<path d="M50 32 Q36 14 28 22 Q24 30 50 32 Q64 14 72 22 Q76 30 50 32Z" class="o m"/>'),
    "afterhours": ('<path d="M58 14 A26 26 0 1 0 84 52 A20 20 0 1 1 58 14Z" style="fill:#ffc05c;stroke:#fff4f0;stroke-width:2.6"/>'
                   + '<polygon points="30,22 32.5,29 40,30 34,34 36,41 30,37 24,41 26,34 20,30 27.5,29" style="fill:#22d8c8;stroke:#fff4f0;stroke-width:1.6"/>'
                   + '<circle cx="24" cy="66" r="3" fill="#ff3ea5"/><circle cx="72" cy="80" r="2.5" fill="#22d8c8"/>'),
}
PACKS = {
    "jester": dict(name="Jester Pack", color="var(--m,#ef4a3c)", ink="#fff", what="Jokers",
                   rule="Pick a joker. Normal shows 2, Jumbo 4, Mega 4 and you keep 2."),
    "tuneup": dict(name="Tune-Up Pack", color="var(--st2,#aab2be)", ink="var(--stk,#1f2630)", what="Tools for one task",
                   rule="Pick a tool, then pick a task card in your deck for it to upgrade (gives that card an enhancement)."),
    "almanac": dict(name="Almanac Pack", color="var(--c,#3f8cff)", ink="#fff", what="Level up an area",
                    rule="Pick an area page. Every task in that area gets +10 Chips and +1 Mult for good (per level)."),
    "wrapped": dict(name="Wrapped Pack", color="var(--g,#e8b443)", ink="#2a1d00", what="Your own tasks, pre-wrapped",
                    rule="Shows upcoming tasks from your deck, each already wearing a random enhancement or edition. Pick one to keep it on."),
    "afterhours": dict(name="After Hours", color="#1a1030", ink="#fff4f0", what="Rare and risky",
                       rule="Only stocks after 21:00, about 1 restock in 6. Powerful cards with a catch."),
}
SIZE = {"normal": ("", "Pick 1 of 3", 4), "jumbo": ("JUMBO", "Pick 1 of 5", 6), "mega": ("MEGA", "Pick 2 of 5", 8)}


def pack(key, size="normal", standalone=True):
    P = PACKS[key]
    w, h = 120, 180
    zz_top = " ".join(f"L{x} {4 if (x // 6) % 2 else 10}" for x in range(6, w - 5, 6))
    zz_bot = " ".join(f"L{x} {h - 4 if (x // 6) % 2 else h - 10}" for x in range(w - 6, 5, -6))
    shape = f"M6 10 {zz_top} V{h-10} {zz_bot} Z"
    lab, pick, price = SIZE[size]
    if key == "jester":
        pick = {"normal": "Pick 1 of 2", "jumbo": "Pick 1 of 4", "mega": "Pick 2 of 4"}[size]
    border = ('<path d="%s" fill="none" stroke="url(#ahg)" stroke-width="3"/>' % shape) if key == "afterhours" else ""
    body = (f'<defs>{GRADS}<linearGradient id="shade{key}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff" stop-opacity=".22"/>'
            f'<stop offset=".5" stop-color="#fff" stop-opacity="0"/><stop offset="1" stop-color="#000" stop-opacity=".28"/></linearGradient>'
            f'<linearGradient id="ahg" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#22d8c8"/><stop offset="1" stop-color="#ff3ea5"/></linearGradient>'
            f'<clipPath id="pc{key}{size}"><path d="{shape}"/></clipPath></defs>'
            f'<path d="{shape}" style="fill:{P["color"]};stroke:var(--k,#1d1a14);stroke-opacity:.35;stroke-width:1.2"/>'
            f'<path d="{shape}" fill="url(#shade{key})"/>'
            f'<g clip-path="url(#pc{key}{size})"><path d="M-10 60 L40 -10 L60 -10 L10 60Z" fill="#fff" opacity=".18"/>'
            f'<path d="M30 200 L130 60 L140 60 L40 200Z" fill="#fff" opacity=".1"/></g>'
            f'<line x1="6" y1="20" x2="{w-6}" y2="20" stroke="{P["ink"]}" stroke-opacity=".35" stroke-dasharray="2 3"/>'
            f'<line x1="6" y1="{h-20}" x2="{w-6}" y2="{h-20}" stroke="{P["ink"]}" stroke-opacity=".35" stroke-dasharray="2 3"/>'
            + border +
            (f'<rect x="{w/2-22}" y="25" width="44" height="13" rx="6.5" style="fill:{P["ink"]}"/>'
             f'<text x="{w/2}" y="34.2" class="j-bd" style="font-size:7.5px;font-weight:800;letter-spacing:1.6px;fill:{P["color"]}">{lab}</text>' if lab else "")
            + f'<circle cx="{w/2}" cy="78" r="33" style="fill:var(--p,#f6f0e1);stroke:{P["ink"]};stroke-width:2.5"/>'
            f'<g transform="translate({w/2-30} 48) scale(.6)">{cls(EMB[key])}</g>'
            f'<text x="{w/2}" y="132" style="font-family:var(--df,Fraunces),serif;font-weight:var(--dw,800);font-size:15px;text-anchor:middle;fill:{P["ink"]}">{P["name"]}</text>'
            f'<text x="{w/2}" y="145" class="j-bd" style="font-size:7.6px;fill:{P["ink"]};opacity:.85">{P["what"]}</text>'
            f'<text x="{w/2}" y="156" class="j-bd" style="font-size:7.6px;font-weight:700;fill:{P["ink"]}">{pick} · ${price}</text>')
    if key == "afterhours":
        body = body.replace("var(--p,#f6f0e1);stroke:#fff4f0", "#2a1846;stroke:#fff4f0")
    return svg(w, h, body, standalone)


# ---------- small pack-content cards ----------
TOOLS = [(ENH[k]["tool"], k, f'Make a task {ENH[k]["name"]}' + (" (repeatable tasks only)" if k == "steel" else " (needs a due date)" if k == "glass" else "")) for k in ENH]
AREAS = ["Health", "Focus", "Home", "Learning", "Work", "Social"]
AFTER = [("Ghost", "ghost", "Give a random joker the Ghost edition"),
         ("Echo", "echo", "Copy one task's enhancement onto another"),
         ("Let Go", "letgo", "Drop a task overdue 14+ days. Gain $3, no penalty"),
         ("Double Shift", "double", "Next 3 plays x2 Mult; lose $5 if you miss today's blind")]


def mini(title, art_svg, line, band, ink="#fff", scale=.5, off=(21, 14), standalone=True, dark=False):
    w, h = 92, 128
    pfill = "#2a1846" if dark else "var(--p,#f6f0e1)"
    words, lines, cur = line.split(), [], ""
    for wd in words:
        if len(cur) + len(wd) + 1 > 20:
            lines.append(cur); cur = wd
        else:
            cur = (cur + " " + wd).strip()
    lines.append(cur)
    txt = "".join(f'<text x="{w/2}" y="{100 + i*9}" class="j-bd" style="font-size:7px;fill:{"#d9cdee" if dark else "var(--s,#7a7260)"}">{l}</text>' for i, l in enumerate(lines))
    body = (f'<rect x="1" y="1" width="{w-2}" height="{h-2}" rx="8" style="fill:{pfill};stroke:var(--k,#1d1a14);stroke-opacity:.15"/>'
            f'<rect x="1" y="1" width="{w-2}" height="62" rx="8" style="fill:{band};opacity:.9"/><rect x="1" y="40" width="{w-2}" height="23" style="fill:{band};opacity:.9"/>'
            f'<g transform="translate({off[0]} {off[1]}) scale({scale})">{art_svg}</g>'
            f'<text x="{w/2}" y="84" style="font-family:var(--df,Fraunces),serif;font-weight:var(--dw,800);font-size:12px;text-anchor:middle;fill:{"#fff4f0" if dark else "var(--k,#1d1a14)"}">{title}</text>'
            + txt)
    return svg(w, h, body, standalone)


def tool_card(name, k, line, standalone=True):
    return mini(name, cls(ICON[k]), line, "var(--st2,#aab2be)", scale=1.1, off=(24, 9), standalone=standalone)


def area_card(a, standalone=True):
    return mini(a, cls(ART[AREA_ART[a]]), "+10 Chips, +1 Mult on every " + a + " task", "var(--c,#3f8cff)", scale=.5, off=(21, 6), standalone=standalone)


def after_card(name, k, line, standalone=True):
    return mini(name, cls(ICON[k]), line, "#3a1d5e", scale=1.1, off=(24, 9), standalone=standalone, dark=True)


def write(path, s):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    open(path, "w").write(s)


if __name__ == "__main__":
    for j in JOKERS:
        write(f"{OUT}/jokers/{j['id']}.svg", joker_card(j))
        write(f"{OUT}/jokers/art-only/{j['id']}.svg", art_only(j["id"]))
    for k, e in ENH.items():
        write(f"{OUT}/wrappers/enhancement-{k}.svg", task_card(*e["task"], enh=k))
    for k in EDI:
        write(f"{OUT}/wrappers/edition-{k}.svg", task_card("Quarterly report", "Work · 2 of 4", 40, edi=k))
    for k in PACKS:
        for s in SIZE:
            write(f"{OUT}/packs/{k}-{s}.svg", pack(k, s))
    for n, k, l in TOOLS:
        write(f"{OUT}/packs/contents/tool-{k}.svg", tool_card(n, k, l))
    for a in AREAS:
        write(f"{OUT}/packs/contents/almanac-{a.lower()}.svg", area_card(a))
    for n, k, l in AFTER:
        write(f"{OUT}/packs/contents/afterhours-{k}.svg", after_card(n, k, l))
    print("ok")
