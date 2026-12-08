# Balatro Todo: guide for Claude

Base URL: the server's address + `/api/v1`. Auth: `Authorization: Bearer <key>` on every request.
All bodies are JSON. Errors are `{"error": "..."}` (404 missing, 409 conflict, 422 bad input).
Dates are `YYYY-MM-DD`. `GET /openapi.json` lists every route.

## Concepts
- **Queue**: ordered backlog. New tasks go to the *end* of the queue and are **not** scheduled for today.
  Only leaf tasks (no open subtasks) appear in `GET /queue`. Tasks with a future `scheduled_date` sort after ready ones.
- **Hand**: what you have chosen to do today (size `hand_size`, default 5). `POST /hand/draw` pulls from the top of the queue.
- **Projects**: any task can have subtasks (`parent_id`), to any depth. Change the plan at any time:
  `PATCH /tasks/{id}`, `POST /tasks/{id}/move`, `/split`, `/drop` (no penalty), `/restore`.
- **Goals** have start/end dates and an optional metric. Tasks can be **anchored** to a goal edge:
  `"anchor": {"goal_id": 3, "edge": "end", "offset_days": 0}`. When the goal's dates change, anchored tasks move too.
- **Scoring**: completing a task or habit scores `chips x mult`. Jokers fire left to right and change both.
  Beat the daily blind (a target score) for bonus coins. Coins buy jokers in the shop.

## Common recipes
Create a project with subtasks:
`POST /tasks {"title":"Redo kitchen","area":"Home","effort":4}` then
`POST /tasks/{id}/split {"titles":["Measure","Order units","Fit worktop"]}`.

"Do pull-ups for 6 weeks, test max reps first and last":
`POST /goals/template {"title":"Pull-ups","weeks":6,"metric_name":"max pull-ups","metric_unit":"reps","target_value":12,"area":"Health",
 "habit":{"title":"Pull-up session","kind":"weekdays","weekdays":[1,3,5]}}`
This creates the goal, a baseline test on the start date, a final test on the end date (both ask for a measurement on completion:
`POST /tasks/{id}/complete {"value": 8}`), and the habit. Add `"checkpoints":[{"title":"Mid-point test","offset_days":21,"measure":true}]` for more.
Moving the goal: `PATCH /goals/{id} {"end_date":"2027-02-01"}` and the final test follows.

Plan the day: `GET /today`, then `POST /hand/draw {}`, then `POST /tasks/{id}/complete {}`.
The complete response contains the scoring trace, coins earned, blind status and any new badges.

Health and Focus are meters (0-100, recent activity decays with a 7-day half-life) with permanent levels. `GET /stats`.
`GET /stats/radar?days=30` returns the spider diagram axes (0-100 each).
Habit kinds: `daily`, `weekdays` (weekdays 1=Mon..7=Sun), `weekly_n` (per_week). Skipping keeps a streak alive.
