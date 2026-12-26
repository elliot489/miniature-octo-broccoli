# Balatro Todo

A todo list scored like Balatro. Completing things plays a hand: `chips x mult`, with jokers you buy with coins changing the maths. The server is Rust (axum + SQLite) with a deliberately basic htmx web UI and a JSON API for Claude. Native macOS and iPhone apps use the same API.

## Run it

```bash
cargo build --release
export BT_DB=balatro.db                 # SQLite file (default ./balatro.db)
export BT_BIND=127.0.0.1:8787           # default; the web UI has no login, so keep it on localhost
./target/release/balatro-todo serve
```

The web UI has no password, so anyone who can reach the address can use it. Keep it on `127.0.0.1`; never bind to `0.0.0.0`. The JSON API still needs a key.

## API key for Claude

```bash
./target/release/balatro-todo key create --name claude --scope write   # shown once; only the hash is stored
./target/release/balatro-todo key list
./target/release/balatro-todo key revoke 1
```

Use `Authorization: Bearer <key>` against `http://127.0.0.1:8787/api/v1`. `read` keys can only GET.
Give Claude `GET /api/v1/guide` (plain-text instructions with recipes) and `GET /api/v1/openapi.json` (route list).

## What it does differently

- **Queue, not "Today".** New tasks join the end of an ordered queue. Today is a *hand* you draw (default 5 cards); undrawn cards simply stay in the queue.
- **Projects as decks of steps.** A project (say, a service request at work) holds an ordered list of steps. Only the next step is dealt into the queue; clear the last one for a coin bonus. Shelve a project to take it out of play.
- **Changing plans.** Tasks nest to any depth; split, move, reorder, or *drop* (no penalty, restorable). Every edit is logged.
- **Goals with schedulable milestones.** A goal gathers tasks between two dates. Number-based goals also get a baseline test on day one and a final test on the last day, *anchored* to the goal's dates so moving the goal moves them. Completing a test records the measurement.
- **Scoring.** Effort sets chips, jokers fire left to right (order matters). Beat the daily blind for coins; five blinds in a row raises the ante. Missing a blind never costs you anything.
- **Badges** for high scores, hot streaks, antes and so on, in Balatro-style rarities. No levelling titles or classes.
- **Health and Focus** meters (a level plus a recent-activity bar that decays) and a spider diagram across areas.

## Develop

```bash
cargo test     # scoring engine + service-layer scenarios (pull-ups goal, blinds, shop, streaks...)
```

Layout: `src/scoring.rs` (pure engine), `src/svc.rs` (domain logic), `src/api.rs` (JSON), `src/web.rs` (htmx pages), `migrations/` (versioned with `PRAGMA user_version`; never edit an applied one, add the next), `seed/jokers.json` (joker catalogue, re-seeded on start), `GUIDE.md` (served to Claude).

Native macOS and iPhone clients: `macos/` (SwiftUI, one Xcode project with shared code, see `macos/README.md`).

Not built yet: MCP wrapper, HTTPS (Tailscale already encrypts traffic; `tailscale serve` can add TLS).
