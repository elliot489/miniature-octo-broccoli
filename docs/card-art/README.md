# Jokers, wrappers and booster packs: what each one does

Built into the server and the macOS app (see GUIDE.md for the API). Every SVG takes its colours from theme variables (`--k` ink, `--p` paper, `--c` chips, `--m` mult, `--g` gold, `--l` green, `--st1..4` steel), so one file works for Felt, Vice Nights and Vice Day. The overview PNGs show all three.

## Jokers (28, `jokers/`)
Each joker in `seed/jokers.json` gets an illustration in place of the big letter. The frame colour shows rarity: chips colour for common, green for uncommon, mult colour for rare, and a spectrum for legendary. `jokers/art-only/` has just the illustration, for the small joker slots.

### xMult jokers (multiply Mult, so scores scale into the billions)
| Joker | Rarity | Buff |
|---|---|---|
| Goal Getter | Uncommon | x1.5 Mult on anything linked to a goal |
| Glass Cannon | Uncommon | x3 Mult on Glass cards (not once they shatter); stacks with Glass for x6 |
| Kaleidoscope | Uncommon | x2 Mult on any card wearing an edition |
| Rally | Uncommon | x0.25 Mult for each play already made today (6th play: x2.25) |
| Ribbon Cutter, Jackpot, Perfectionist | Rare | x2 Mult on their conditions |
| Closer | Rare | x1.5 Mult from the 5th play of the day on |
| Hot Hand | Rare | x0.5 Mult per day of blind streak (10 days: x6) |
| Ensemble | Rare | x0.5 Mult per other joker held (4 others: x3) |
| Midas | Legendary | x1.25 Mult on everything |
| Compound Interest | Legendary | x0.1 Mult per blind ever beaten (50 blinds: x6) |

Scaling jokers stay silent until they have something to multiply. Order matters: put +Mult jokers left of xMult jokers. Scores, chips and mult of 1,000 or more show in scientific form (1735 is 1.735e3).

## Enhancements (one per task card, `wrappers/enhancement-*.svg`)
| Wrapper | Buff | Rule |
|---|---|---|
| **Steel** | +N Mult on set N | For repeatable tasks like 5 sets of pull-ups. The card stays in your hand after each play until every set is logged. Set 1 adds +1 Mult, set 2 adds +2, and so on. Logging every set on the same day pays +$1. |
| Gold | +$2 when played | Best on chores you keep putting off. |
| Glass | x2 Mult, breaks if late | If you play it after its due date it shatters: the card still scores, but the Glass is gone. Needs a due date. |
| Stone | Flat +50 Chips | Always +50 whatever the effort, but no jokers trigger on it. For dull admin. |
| Lucky | 1 in 4: +10 Mult | Also 1 in 8: +$5. |
| Wild | Counts as every area | Every area joker (Iron Body, Scholar, Hustler…) triggers on it. |
| Bonus | +30 Chips | Simple, and stacks with an edition. |
| Heat | +4 Mult, heats up | +1 more per day of your current blind streak (max +8). Losing the streak cools it back to +4. (Built version: tasks are played once, so Heat follows your blind streak instead of the card's own streak.) |

## Editions (wrapper finish for a task or a joker, `wrappers/edition-*.svg`)
| Edition | Buff |
|---|---|
| Foil | +50 Chips |
| Holo | +10 Mult |
| Prism | x1.5 Mult |
| Ghost | Takes no slot: no joker slot on a joker, and doesn't count toward hand size on a task |

A card can have one enhancement and one edition at the same time.

## Booster packs (`packs/`)
The Shop stocks 2 random packs each restock, next to the jokers. Sizes: Normal $4 (pick 1 of 3), Jumbo $6 (pick 1 of 5), Mega $8 (pick 2 of 5). Jester packs show one fewer card.

| Pack | What you pick | Buffs a specific task? |
|---|---|---|
| Jester Pack | A joker | No |
| **Tune-Up Pack** | A tool, then the task card in your deck it upgrades: Anvil (Steel, repeatable tasks only), Gilding (Gold), Kiln (Glass, needs a due date), Quarry (Stone), Clover (Lucky), Chameleon (Wild), Chip Stack (Bonus), Spark (Heat) | Yes, one task you choose |
| **Almanac Pack** | An area page (Health, Focus, Home, Learning, Work, Social). Every task in that area gets +10 Chips and +1 Mult per level, for good | Yes, a whole area |
| **Wrapped Pack** | One of your own upcoming tasks, shown already wearing a random enhancement or edition | Yes, the task you pick |
| After Hours | Rare and risky. Only stocks after 21:00, about 1 restock in 6. Ghost (Ghost edition on a random joker), Echo (copy one task's enhancement onto another), Let Go (drop a task overdue 14+ days, gain $3, no penalty), Double Shift (next 3 plays x2 Mult, lose $5 if you miss today's blind) | Echo does |

## Files
- `overview-felt.png`, `overview-vice-nights.png`, `overview-vice-day.png`: everything on one sheet per theme
- `themes-side-by-side.png`: a sample of jokers, wrappers and packs in all three themes
- Generator: `python3 gen.py <out> <repo>` writes the SVGs, `python3 sheet.py <out> <repo>` + `node shot.js <out> 2` the overview sheets, and `python3 render_app.py && node render_app.js macos/BlindAndBloom/BlindAndBloom/Art` re-renders the app's per-theme PNGs.
