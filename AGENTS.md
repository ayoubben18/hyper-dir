# hyper-dir

An always-open desktop app for reading many projects at once: their files, their git worktrees, their changes and their git status, with search across every project.

## Ownership

You own this codebase. Refactor freely, and structure it in the cleanest, most scalable and most maintainable way you can. Don't bend new work around a design that should change; change the design.

## Reference design

The chosen layout is `docs/prototypes/rail-git.html` (open it in a browser). It is the reference for the UI, not code to reuse.

<!-- ab-method:start -->
## AB Method

This project uses the AB Method. Before running any AB Method workflow,
check `.ab-method/structure/index.yaml` — it defines where each workflow
reads from and writes to. Paths are user-configurable; never hardcode them.

Workflows are available as skills (prefix `ab-`). Invoke one explicitly
with `/skills` or `$ab-<name>`, or describe your intent and Codex will
match it:

- `ab-mastermind` — intelligent entry point: routes your intent to the right workflow, helps decide goal vs task vs roadmap, explains the method
- `ab-analyze-project` — full architecture sweep
- `ab-analyze-frontend` / `ab-analyze-backend` — refresh one layer's patterns doc
- `ab-create-roadmap` — turn a bigger idea into a dependency-ordered DAG of tasks; plan each via ab-create-task
- `ab-start-roadmap` — execute a planned roadmap in dependency order (independent tasks optionally parallel)
- `ab-create-task` — define a holistic task: deepening scan, placement, seam design, composed missions (roadmap-aware: syncs its roadmap entry)
- `ab-create-task-from-handoff` — resume a handoff spun off mid-grill into a task
- `ab-create-goal` — produce a prompt for an autonomous /goal loop
- `ab-extend-goal` — extend an existing goal
- `ab-resume-task` — continue an existing task, one mission at a time
- `ab-start-task` — run an existing task autonomously to a reviewed PR (subagent per mission or `inline`, commit per green mission)
- `ab-extend-task` — append missions to a task
- `ab-update-architecture` — refresh architecture docs
- `ab-cleanup` — compact docs to budget, split pattern docs, remove task leftovers (also the 4.0 migration)
- `prototype-ui` — explore new UI as disposable HTML variants with a picker, before building
- `adopt-or-build` — before building a large or solved capability, vet open-source libraries (maintained, exact fit) and decide adopt or build
- `review-pr` — final review on an open PR: seams, coding rules and security, three fresh-context reviewers

Principles: always grill before defining work (`grill-with-docs`); the plan
deepens what the task touches and records where each capability lives
(reuse / extend / extract / adopt / introduce); a new seam is designed and written
to `docs/seams/` before any code; missions are composed slices tagged
`verify: build` or `verify: repro` (bug fix, test first); the protect step
writes the tests through seam interfaces once the code exists; autonomous
runs end in a draft PR reviewed by `review-pr` (seams + coding rules + security);
read `docs/seams/` before placing code; `progress-tracker.md` is the
single source of truth per task. Follow `.ab-method/rules/` (communication, code, docs) in every
workflow. Domain and architecture docs have word budgets: edit them in
place and run `node .ab-method/scripts/check-docs.js` after any doc write.

Critics bracket every implementation, and all of them stay silent unless
there is a real problem. Before implementing, `critique-plan` stress-tests
the drafted plan against the domain model; for a whole roadmap,
`reconcile-roadmap` checks the finished plans cohere with each other. After
implementing, `review-implementation` runs three critics on the diff
(cleaner-architecture, slop-defender, reusability-inspector), then
`sync-architecture` finds what the change introduced that the docs do not
yet capture. Autonomous runs apply only safe fixes / in-place doc edits
and write the rest to `review.md` next to the tracker.

`change-map` runs on BOTH sides, as one artifact per task
(`docs/tasks/<slug>/change-map.md`). Before implementing it predicts which
modules the missions will add, change or touch; after the reviewers pass it
derives the same map from the real commit range, and reports the DRIFT —
modules the task reached that nobody planned for, modules the plan named
that it never touched, verdicts heavier than predicted. Rows are modules as
`CONTEXT.md` names them, not directories. The planned map is never edited to
match reality and never back-filled from a diff: being wrong on the page is
what makes the drift measurable. The map reports and routes; it never edits
code or docs.

Two things a grill must never do silently. When a tangent surfaces that
deserves its own task, capture it with the `handoff` skill under
`docs/handoffs/` instead of derailing — resume it later with
`ab-create-task-from-handoff`. When a question cannot be answered yet
(blocked on a person, a contract, data that does not exist), park it in
`unresolved-questions.md` with an agreed placeholder behind a `TODO(UQ-n)`
seam and mark the missions that build on it `⚠️ UQ-n` — never guess the
answer. Both are rare; guessing is never the alternative.

A roadmap may be deliberately incomplete: `roadmap.md` can carry
`## Open decisions` (answerable questions that block planning),
`## Not yet specified` (fog you cannot phrase sharply yet) and
`## Out of scope`. Fog graduates into tasks during planning only —
`ab-start-roadmap` reports candidates and never reshapes the map.

Architecture vocabulary (module, interface, depth, seam, adapter, leverage,
locality, the deletion test) has one source: the `codebase-design` skill.
<!-- ab-method:end -->
