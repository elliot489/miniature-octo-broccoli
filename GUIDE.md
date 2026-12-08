# Balatro Todo: guide for Claude

Base URL: the server's address + `/api/v1`. Auth: `Authorization: Bearer <key>` on every request.
All bodies are JSON. Errors are `{"error": "..."}` (404 missing, 409 conflict, 422 bad input).
Dates are `YYYY-MM-DD`. `GET /openapi.json` lists every route.

## Concepts
- **Queue**: ordered backlog. New tasks go to the *end* of the queue and are **not** scheduled for today.
  Only leaf tasks (no open subtasks) appear in `GET /queue`. Tasks with a future `scheduled_date` sort after ready ones.
- **Hand**: what you have chosen to do today (size `hand_size`, default 5). `POST /hand/draw` pulls from the top of the queue.
- **Projects**: a container for multi-step work (e.g. a service request) with an ordered list of **steps**.
  Steps are ordinary tasks (`project_id` set) and score like any task. With `in_order` (default) only the next open
  step is in the queue; completing it deals the next. Clearing the last step pays a coin bonus (1 per step, 2-10).
  `status` is `active`, `shelved` (hidden from the queue) or `completed`. Undoing a step reopens a cleared project.
- **Subtasks**: any task outside a project can have subtasks (`parent_id`), to any depth. Change the plan at any time:
  `PATCH /tasks/{id}`, `POST /tasks/{id}/move`, `/split`, `/drop` (no penalty), `/restore`.
- **Goals** have start/end dates and an optional metric. Only number-based goals get baseline/final tests.
  A goal completes when its last open task is completed on or after its end date, or via `PATCH /goals/{id} {"status":"completed"}`. Tasks can be **anchored** to a goal edge:
  `"anchor": {"goal_id": 3, "edge": "end", "offset_days": 0}`. When the goal's dates change, anchored tasks move too.
- **Scoring**: completing a task scores `chips x mult`. Jokers fire left to right and change both.
  Beat the daily blind (a target score) for bonus coins. Coins buy jokers and booster packs in the shop.
- **Sets**: a task can be done in sets (`"sets": 5` on create or PATCH, 1-20). Each `complete` logs one set and scores
  it; the card stays queued and in the hand until the last set, which completes it. The response has `set: {done, total}`.
- **Wrappers**: a task can carry one `enhancement` (steel, gold, glass, stone, lucky, wild, bonus, heat) and one `edition`
  (foil, holo, prism, ghost); jokers can carry an edition too. Steel: +N Mult on set N, needs sets, +$1 if every set lands
  the same day. Gold +$2. Glass x2 Mult, needs a due date, shatters if played late. Stone flat 50 Chips, no jokers.
  Lucky 1/4 +10 Mult, 1/8 +$5. Wild counts as every area. Bonus +30 Chips. Heat +4 Mult +1 per blind-streak day (max +8).
  Foil +50 Chips, Holo +10 Mult, Prism x1.5 Mult, Ghost takes no hand slot (task) or joker slot (joker).
  Order: area level, enhancement, edition, jokers (each joker's edition after it), Double Shift.
- **Booster packs**: `GET /shop` has `packs` (2 per restock) and `open_pack`. `POST /shop/packs/buy {"slot":0}` opens one;
  `POST /shop/pack/choose {"index":1,"task_id":42}` takes a card (tools, Echo and Let Go need `task_id`, Echo also
  `source_id`); `POST /shop/pack/skip` closes it. Kinds: jester (jokers), tuneup (tools that enhance a task), almanac
  (area levels: +10 Chips +1 Mult per level), wrapped (your tasks pre-wrapped), afterhours (after 21:00: Ghost, Echo,
  Let Go, Double Shift). Sizes: normal $4 pick 1 of 3, jumbo $6 1 of 5, mega $8 2 of 5 (jester shows one fewer).
- **Habit goals**: a goal with `"cadence": "daily"|"weekly"` and `"cadence_target": n` tracks a habit ("run 2x a week",
  "an apple every day"). `POST /goals/{id}/checkin` ticks it off for today and scores like a card (effort `habit_effort`);
  `POST /goals/{id}/checkin/undo` takes back today's latest. Goals then carry `habit: {count, target, done, streak, last7, can_check_in}`.
- **Demo table**: the same API under `/api/v1/demo/...`, on its own database (`BT_DEMO_DB`, default `balatro-demo.db`)
  with limitless money. `POST /api/v1/demo/deal {"count":12}` deals random tasks; `POST /api/v1/demo/reset` wipes it.

## Common recipes
Create a project with steps (worked in order):
`POST /projects {"title":"SR-1042 printer fleet","area":"Work","effort":3,"due_date":"2026-12-19",
 "steps":["Triage","Agree scope with customer",{"title":"Replace units","effort":5},"Test and close"]}`
Add steps later: `POST /projects/{id}/steps {"steps":["Follow-up call"]}`. Reorder: `POST /projects/{id}/steps/reorder {"ids":[12,10,11]}`.
Complete a step like any task: `POST /tasks/{step_id}/complete {}`; the response has `project_cleared` when it was the last step.
`GET /projects/{id}` shows the steps in order and `next_step`.

Split one task into subtasks: `POST /tasks/{id}/split {"titles":["Measure","Order units","Fit worktop"]}`.

A habit: `POST /goals/template {"title":"Run twice a week","weeks":12,"area":"Health","cadence":"weekly","cadence_target":2}`,
then `POST /goals/{id}/checkin` each time you run.

A goal that is not about a number:
`POST /goals/template {"title":"Get promoted","weeks":12,"area":"Work","tasks":["Write up wins",{"title":"Talk to manager","effort":3}]}`

"Do pull-ups for 6 weeks, test max reps first and last" (number-based, so it gets tests):
`POST /goals/template {"title":"Pull-ups","weeks":6,"metric_name":"max pull-ups","metric_unit":"reps","target_value":12,"area":"Health"}`
This creates the goal, a baseline test on the start date and a final test on the end date (both ask for a measurement on completion:
`POST /tasks/{id}/complete {"value": 8}`). Pass `"tests": false` to keep a metric without tests. Add `"checkpoints":[{"title":"Mid-point test","offset_days":21,"measure":true}]` for more.
Moving the goal: `PATCH /goals/{id} {"end_date":"2027-02-01"}` and the final test follows.

Plan the day: `GET /today`, then `POST /hand/draw {}`, then `POST /tasks/{id}/complete {}`.
The complete response contains the scoring trace, coins earned, blind status and any new badges.

Health and Focus are meters (0-100, recent activity decays with a 7-day half-life) with permanent levels. `GET /stats`.
`GET /stats/radar?days=30` returns the spider diagram axes (0-100 each).
