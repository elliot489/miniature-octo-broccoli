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
  Beat the daily blind (a target score) for bonus coins. Coins buy jokers in the shop.

## Common recipes
Create a project with steps (worked in order):
`POST /projects {"title":"SR-1042 printer fleet","area":"Work","effort":3,"due_date":"2026-12-19",
 "steps":["Triage","Agree scope with customer",{"title":"Replace units","effort":5},"Test and close"]}`
Add steps later: `POST /projects/{id}/steps {"steps":["Follow-up call"]}`. Reorder: `POST /projects/{id}/steps/reorder {"ids":[12,10,11]}`.
Complete a step like any task: `POST /tasks/{step_id}/complete {}`; the response has `project_cleared` when it was the last step.
`GET /projects/{id}` shows the steps in order and `next_step`.

Split one task into subtasks: `POST /tasks/{id}/split {"titles":["Measure","Order units","Fit worktop"]}`.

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
