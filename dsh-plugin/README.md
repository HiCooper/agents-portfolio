# Captain

A native DSH Web panel for the portfolio. The left sidebar gains a **Captain** entry;
selecting it opens the full **What should move forward now** page in the main column.
There is no bottom bar and no overlay.

## Page

- Header: **Captain** eyebrow, **What should move forward now** title, the portfolio date
  and the last refresh time, with a **Refresh** action.
- Four summary blocks: pending / decided / due / current batch.
- Three tabs:
  - **Current batch** — `cs today --peek` cards with priority, risk, class, project,
    title, question, recommendation, option buttons, deadline and defer.
  - **All pending** — every `open`/`deferred` card across active projects. A row opens
    the same complete card; a card outside the current batch can still be decided or
    deferred. Current-batch cards carry a badge.
  - **History** — decided/expired/cancelled cards; expanding a row shows the outcome
    status, evidence, and `task` / `PR` / `commit` / link artifacts.
- **R3** cards show an inline second confirmation: nothing is sent until **Confirm**;
  the copy states that confirming records the decision and never executes anything.
- **Defer** moves a card to tomorrow 10:00 local time with reason “plugin defer”.
- **Sessions waiting for you** sits between the summary blocks and the tabs. It lists
  DSH Sessions whose passive `session.state` reports pending `approval`, `question` or
  `other` input, with a kind chip, the Session title, the matched portfolio project (or
  **Unregistered project** plus the Workspace title), the update time, and an
  **Open session** button. The button calls `ctx.uiWorkspace.openSession(sessionId)`
  and does not switch the sidebar panel. Loading, empty, and unavailable states are
  explicit; an unavailable scan never blocks the tabs or decisions.
- The sidebar **Captain** glyph carries a small red dot while at least one Session is
  waiting. It never opens the page, shows a toast, or answers anything.
- Snapshot refresh runs every 30 s only while the panel is selected and the page is
  visible; it also refreshes immediately after an action.
- Explicit loading / empty / error states; a failed backlog or due read does not take
  down the current batch.
- The DSH attention scan is owned by the plugin (`apply` scope), not by the page: it
  runs every 30 s while the document is visible, survives Captain panel switches, and
  aborts only when the plugin is disposed. The page and the sidebar dot subscribe to
  the same store, so open/close does not restart scanning. It reads Session and
  Workspace snapshots plus `ctx.remote.session.state` only.

All copy and colors come from the DSH locale and alias tokens. The page inherits the DSH
font, uses `--dsw-radius-*` and flat `--dsw-alias-*` fills, and has no independent visual
system, heavy borders, or shadows. At 390 px the column uses a 16 px inset and does not
scroll horizontally.

## Data path

The page never talks to the portfolio HTTP server. It calls the bundle's Host route
through `ctx.connection.rpc.call('/api', 'portfolio', …)`, and the Host runs the local
`cs` CLI with an argument array (no shell), 10 s timeout, 4 MB buffer:

| action | CLI |
| --- | --- |
| `snapshot` | `cs today --peek --json`, `cs backlog --json`, `cs due --json` in parallel |
| `decide` | re-reads `cs backlog --json`, checks R3, then `cs decide <id> <option> [--note] --json` |
| `defer` | `cs defer <id> --until <iso> --reason <text> --json` |

Binary resolution order: `CS_BIN`, then `cs` on `PATH`, then
`~/Projects/portfolio/target/release/cs`. The Host inherits `PORTFOLIO_DB` from the DSH
process, so a test database can be isolated without touching the default one.

The attention section is browser-side only; no `cs` call is involved. It reads
`ctx.sessions.list.getSnapshot()`, `ctx.workspaces.list.getSnapshot()`, and passive
`ctx.remote.session.state({sessionId})` results (10 s per-call bound), keeps at most the
30 newest unarchived non-blank non-subagent Sessions, skips per-Session failures (a cold list with no readable state is empty, not an error), and
maps Workspace/cwd paths to `today.projects[].workspace`. It never reads `state.queue`
or message content. The client injects `sessions`, `workspaces`, `remote`,
`remote.session`, and `uiWorkspace`; `package.json` adds the session-controller,
workspace-controller, remotes, and ui-workspace client packages.

## Install (test profile)

```bash
dsh plugin --profile portfolio-test add link:/Users/xuean/Projects/portfolio/dsh-plugin
# add "@local/portfolio" to dsh.profile.bundles in
# ~/.dsh/profiles/portfolio-test/package.json
PORTFOLIO_DB=/tmp/portfolio-test.db \
CS_BIN=/Users/xuean/Projects/portfolio/target/debug/cs \
dsh --profile portfolio-test --port 8799 --no-open
```

For the daily profile, run the same command with `--profile web`; an already running
`dsh web` process must be restarted to load the new bundle.

The sidebar entry uses `sidebar.panellist`; the page registers the keyed `main` slot with
`key: 'portfolio'`. DSH handles the row button, selected state, and panel navigation.

## Safety

- The Host route is the shared authenticated `/api` Connection route; the CLI is invoked
  with an argument array, so decision text never becomes a shell command.
- Card text is rendered as text only, never interpreted.
- R3 is enforced twice: the page asks for confirmation and the Host refuses an R3
  `decide` without `confirm_r3: true`.
- Attention discovery is passive: it shows only title/Workspace/kind/time, never message
  content, never answers or approves, and never writes a `cs` decision.
- Nothing auto-opens DSH, auto-executes a decision, writes project files, or commits.
