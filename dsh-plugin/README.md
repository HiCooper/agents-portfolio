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
- A **Custody** tab attaches a DSH Session id, lists attached Sessions, switches
  L1/L2, releases a Session, and shows the newest Captain audit rows. Each waiting
  attention row also offers **Attach** (L1) and shows a `Custodied · L1/L2` badge
  once attached.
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

## Session custody

Attaching a Session makes the Captain a bounded proxy for that Session. The
registry lives in `~/.dsh/portfolio/custody.json`; `PORTFOLIO_CUSTODY_FILE`
overrides the path. The store and audit log are owner-only (0600).

- **L1 (default)** — observe only. Every approval/question is delegated to the normal
  DSH interaction UI; the Captain only records an audit row.
- **L2** — answers *low-risk* `user-questions/request` batches with the Session's own
  model route, after a deterministic safety gate. Production, deploy, migration,
  deletion, external send, credentials, permissions, spending, product tradeoffs,
  plan review, approval intent, and multi-select batches are always delegated.
- **Approvals** are delegated by default. A Session can opt into an exact tool
  allowlist through `auto_approve_tools` in the custody store; only then is the model
  asked, and only a low-risk allow returns `allowed-once`.
- Every answer/escalation is appended to `~/.dsh/portfolio/custody-log.jsonl`.
- Every escalation sends one macOS notification (title 船长), coalesced to at most
  one per Session/kind per five minutes. The per-row **Notify** checkbox disables it
  for that Session.
- The Captain never executes project actions, writes project files, or answers a
  free-form `other` pending input. Claude Code sessions are not attachable yet.

## Claude Code inbox and write-back

Claude Code hooks append normalized events to
`~/.dsh/portfolio/claude-events.jsonl` (`PORTFOLIO_CLAUDE_EVENTS` overrides the
path). Install them with:

```bash
cd ~/Projects/portfolio
node scripts/install-claude-hooks.mjs
# remove only these entries later
node scripts/install-claude-hooks.mjs --uninstall
```

The installer backs up `~/.claude/settings.json`, merges only its own entries,
and preserves every other setting. Installed hooks: `PermissionRequest`,
`PermissionDenied`, `PreToolUse` / `PostToolUse` for
`AskUserQuestion|ExitPlanMode`, `Stop`, `Interrupt`, `SessionStart`, and
`SessionEnd`.

The Captain's **Claude Code** tab lists pending questions, plan approvals, and
permission requests. Attach a session at **L1 (read-only)** to only show and
notify. Attach at **L2** to let the local broker write back:

- **Questions** — only when the deterministic gate passes and the model answers
  with labels actually offered by the question. The hook returns
  `permissionDecision: "allow"` plus `updatedInput.answers`.
- **Permissions** — only when the exact tool is in the custody entry's
  `auto_approve_tools` **and** the model rates the exact call low-risk. The hook
  returns `decision.behavior: "allow"` for that one call; it never writes
  `updatedPermissions`.
- **Plan approval** (`ExitPlanMode`) is notify-only in this version.

The hook asks the broker over `~/.dsh/portfolio/captain.sock` (0600;
`PORTFOLIO_CAPTAIN_SOCKET` overrides). It waits up to 12 s; the Claude Code hook
timeout is 20 s for `PreToolUse` / `PermissionRequest`. If DSH is not running,
the broker escalates, the model fails, the answer fails validation, or the
socket times out, the hook prints nothing and exits 0 — Claude Code's normal
question/permission UI takes over. The event is appended before the decision, so
the inbox always sees the request.

Caveats: workspace trust gates hooks until the folder is trusted; the command
stores the absolute Node path used at install time (re-run after a Node
upgrade); a new Claude Code session is needed before new hooks are active. The
broker uses the DSH default model route.

## Data path

The page never talks to the portfolio HTTP server. It calls the bundle's Host route
through `ctx.connection.rpc.call('/api', 'portfolio', …)`, and the Host runs the local
`cs` CLI with an argument array (no shell), 10 s timeout, 4 MB buffer:

| action | CLI |
| --- | --- |
| `snapshot` | `cs today --peek --json`, `cs backlog --json`, `cs due --json` in parallel, plus the custody registry and newest audit rows |
| `decide` | re-reads `cs backlog --json`, checks R3, then `cs decide <id> <option> [--note] --json` |
| `defer` | `cs defer <id> --until <iso> --reason <text> --json` |
| `custody.*` | reads/writes the custody store and audit log; never calls `cs` |
| Claude tab | reads `~/.dsh/portfolio/claude-events.jsonl` written by the Claude Code hook; L2 decisions go through the local broker socket |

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

## Test

```bash
cd dsh-plugin
node --test test/*.test.mjs

# UI smoke against a portfolio-test profile on :8799
DSH_TOKEN=<profile token> NODE_PATH=$(npm root -g) node test/ui-smoke.cjs
DSH_TOKEN=<profile token> NODE_PATH=$(npm root -g) node test/custody-smoke.cjs
DSH_TOKEN=<profile token> NODE_PATH=$(npm root -g) node test/claude-smoke.cjs
```

`claude-smoke.cjs` expects the test profile to run with
`PORTFOLIO_CLAUDE_EVENTS` pointing at a temp JSONL seeded through
`scripts/claude-captain-hook.mjs`; it attaches a Claude entry at L1, switches it
to L2, checks the row badge, and releases it.

`custody-smoke.cjs` attaches `smoke-session-1` as L2 through the Custody tab,
checks the row/policy, then releases it. It needs
`PORTFOLIO_CUSTODY_FILE=/tmp/...` on the test profile so it never touches the
daily custody registry.

`verify-live.cjs` is the real-model end-to-end check. Start a SECOND web-profile
instance on a spare port (for example `8800`) with a temp DB and custody file,
then:

```bash
DSH_TOKEN=<token> DSH_PORT=8800 \
PORTFOLIO_CUSTODY_FILE=/tmp/portfolio-custody-test.json \
NODE_PATH=$(npm root -g) node test/verify-live.cjs
```

It creates one session, attaches it as L2, asks a `user-questions` question,
prints the audit decision, and deletes the session through
`@local/session-delete`. Never point it at the live 3080 process.

## Safety

- The Host route is the shared authenticated `/api` Connection route; the CLI is invoked
  with an argument array, so decision text never becomes a shell command.
- Card text is rendered as text only, never interpreted.
- R3 is enforced twice: the page asks for confirmation and the Host refuses an R3
  `decide` without `confirm_r3: true`.
- Attention discovery is passive: it shows only title/Workspace/kind/time and never
  writes a `cs` decision. Custody L2 may answer a low-risk question after the
  deterministic gate and model review; approvals remain delegated unless the exact
  tool is in `auto_approve_tools`.
- Claude Code defaults to L1 read-only. At L2 the hook may answer an offered
  question or allow an explicitly allowlisted tool once; it never writes arbitrary
  content, never auto-denies, and never adds persistent permission rules.
- Nothing auto-opens DSH, auto-executes a decision, writes project files, or commits.
