"""Joker illustrations (100x100 box) live in joker_art.json, already class-prefixed.
Icons below use short class tokens that gen.cls() prefixes with j-.
All colours come from CSS variables, so the art re-tints per theme.
"""
import json, math, os

ART = json.load(open(os.path.join(os.path.dirname(__file__), "joker_art.json")))


def star(x, y, r, cls="g"):
    pts = []
    for i in range(8):
        a = math.pi / 4 * i - math.pi / 2
        rr = r if i % 2 == 0 else r * 0.38
        pts.append(f"{x + rr * math.cos(a):.1f},{y + rr * math.sin(a):.1f}")
    return f'<polygon points="{" ".join(pts)}" class="o {cls} thin"/>'


AREA_ART = {"Health": "iron_body", "Focus": "deep_focus", "Home": "homebody",
            "Learning": "scholar", "Work": "hustler", "Social": "social_butterfly"}

ICON = {}
ICON["steel"] = ('<polygon points="20,4 34,12 34,28 20,36 6,28 6,12" class="o stl"/>'
                 '<circle cx="20" cy="20" r="6.5" class="o p thin"/>')
ICON["gold"] = ('<circle cx="20" cy="20" r="15" class="o g"/><circle cx="20" cy="20" r="10.5" class="o n thin"/>'
                '<text x="20" y="25.5" class="tx k" font-size="15">$</text>')
ICON["glass"] = ('<path d="M10 6 H30 L34 34 H6Z" class="o c" opacity=".45"/><path d="M10 6 H30 L34 34 H6Z" class="o n"/>'
                 '<path d="M14 12 L11 24 M19 11 L17 18" class="hl"/><path d="M27 20 L22 26 L25 30" class="o n thin"/>')
ICON["stone"] = '<path d="M6 28 L10 13 L22 6 L33 12 L35 27 L24 35 L11 34Z" class="o rock"/><path d="M14 18 L21 22 L28 17 M19 28 L21 22" class="o n thin"/>'
ICON["lucky"] = ('<circle cx="14" cy="14" r="7" class="o l"/><circle cx="26" cy="14" r="7" class="o l"/>'
                 '<circle cx="14" cy="26" r="7" class="o l"/><circle cx="26" cy="26" r="7" class="o l"/>'
                 '<path d="M24 24 Q30 32 34 37" class="o n"/>')
ICON["wild"] = ('<path d="M20 20 Q8 4 20 4 Q32 4 20 20Z" class="o c"/><path d="M20 20 Q36 8 36 20 Q36 32 20 20Z" class="o m"/>'
                '<path d="M20 20 Q32 36 20 36 Q8 36 20 20Z" class="o g"/><path d="M20 20 Q4 32 4 20 Q4 8 20 20Z" class="o l"/>')
ICON["bonus"] = ('<circle cx="20" cy="20" r="15" class="o c"/><circle cx="20" cy="20" r="11" class="dashp"/>'
                 '<circle cx="20" cy="20" r="6" class="o p thin"/>')
ICON["heat"] = ('<path d="M20 4 Q30 14 30 24 A10 10 0 0 1 10 24 Q10 18 15 13 Q15 20 19 21 Q16 12 20 4Z" class="o m"/>'
                '<path d="M20 34 A5 5 0 0 1 15 28 Q15 24 20 19 Q25 24 25 28 A5 5 0 0 1 20 34Z" class="g"/>')
ICON["ghost"] = ('<path d="M8 34 V18 A12 12 0 0 1 32 18 V34 L28 30 L24 34 L20 30 L16 34 L12 30Z" class="o p"/>'
                 '<circle cx="15.5" cy="18" r="2.4" class="k"/><circle cx="24.5" cy="18" r="2.4" class="k"/>')
ICON["echo"] = ('<rect x="5" y="5" width="18" height="25" rx="3" class="o c"/>'
                '<rect x="17" y="10" width="18" height="25" rx="3" class="o m"/>'
                '<path d="M21 22 h10 M28 18 l4 4 l-4 4" class="o n thin"/>')
ICON["letgo"] = ('<path d="M7 6 H20 L17 14 L21 22 L18 34 H7Z" class="o p"/>'
                 '<path d="M24 8 H34 V36 H22 L25 24 L21 16Z" class="o p" transform="rotate(10 28 22)"/>'
                 '<text x="12.5" y="25" class="tx g" font-size="10">$</text>')
ICON["double"] = ('<circle cx="20" cy="21" r="14" class="o p"/><path d="M20 12 V21 L26 25" class="o n"/>'
                  '<text x="31" y="11" class="tx dsp m" font-size="11">2x</text>')
