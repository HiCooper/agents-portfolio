/**
 * Host half of the portfolio bundle.
 *
 * The Web Client reaches the Host through one exact, authenticated, owner-only
 * Fetch route on the shared `/api` Connection channel. The route answers with
 * the same `client-request` / `server-response` envelope that
 * `ctx.connection.rpc.call()` speaks, so no generated Remote contract is
 * involved.
 *
 * Every operation shells out to the local `cs` CLI with an argument array (never
 * a shell string). `CS_BIN` wins, then `cs` on PATH, then the repository's
 * release build. Each call is bounded to 10 s with a 4 MB output buffer.
 */

import { execFile } from 'node:child_process'
import { homedir } from 'node:os'
import { join } from 'node:path'
import { promisify } from 'node:util'

import {
  CUSTODY_LOG_LIMIT,
  createCustodyController,
  createCustodyStore,
  custodyFilePath,
  custodyLogPath,
  defaultEscalationNotify,
  readCustodyLog,
  requireSessionId,
} from './custody.js'
import {
  activeClaudeEvents,
  captainSocketPath,
  claudeEventsPath,
  createClaudeEventWatcher,
  readClaudeEvents,
} from './claude-events.js'
import { createClaudeBroker } from './claude-broker.js'

export const name = 'portfolio'
export const inject = ['connection', 'sessions', 'llm', 'sessionController']

const execFileAsync = promisify(execFile)

/** Exact route on the shared `/api` channel; the Client calls endpoint `portfolio`. */
const CHANNEL = '/api'
const ENDPOINT = 'portfolio'
const ROUTE_PATH = `${CHANNEL}/${ENDPOINT}`
const ROUTE_METHODS = ['POST']
/** `cs` invocations are short; anything slower is treated as a hung database. */
const CS_TIMEOUT_MS = 10_000
const CS_MAX_BUFFER = 4 * 1024 * 1024
/** Decision and option ids share the CLI's strict shape. */
const DECISION_ID = /^D-[A-Za-z0-9._-]+$/
const OPTION_ID = /^[A-Za-z0-9._-]+$/
const CONTROL_CHARACTER = /[\u0000-\u001F\u007F]/
const MAX_NOTE_LENGTH = 200
const MAX_UNTIL_LENGTH = 64

/** A failure the Client can act on, carrying a stable code. */
class CsError extends Error {
  /**
   * @param code - stable `portfolio/...` code.
   * @param message - diagnostic message.
   */
  constructor(code, message) {
    super(message)
    this.name = 'CsError'
    this.code = code
  }
}

/**
 * Register the portfolio route. The route lives on the Connection service's
 * fiber, so a bundle reload replaces it instead of stacking handlers.
 * @param ctx - plugin context carrying the Connection service.
 */
export function apply(ctx) {
  const store = createCustodyStore({ file: custodyFilePath() })
  const custody = createCustodyController(ctx, {
    store,
    logFile: custodyLogPath(),
  })
  ctx.effect(() => custody.install(), 'portfolio: custody interceptors')
  const claudeWatcher = createClaudeEventWatcher({
    file: claudeEventsPath(),
    store,
    notify: defaultEscalationNotify,
  })
  ctx.effect(() => claudeWatcher.start(), 'portfolio: claude event watcher')
  const claudeBroker = createClaudeBroker({
    ctx,
    store,
    socketPath: captainSocketPath(),
    eventFile: claudeEventsPath(),
    logFile: custodyLogPath(),
  })
  ctx.effect(() => claudeBroker.start(), 'portfolio: claude decision broker')
  ctx.connection.fetch.register({
    path: ROUTE_PATH,
    methods: ROUTE_METHODS,
    requestBody: 'buffered',
    fetch: request => handleRequest(request, custody),
  })
}

/**
 * Answer one `client-request` envelope with a `server-response` envelope.
 * @param request - the exact route's Fetch request.
 * @returns the framed response.
 */
async function handleRequest(request, custody) {
  if (request.method !== 'POST') return plain(405, 'method not allowed')
  const mediaType = request.headers.get('content-type')?.split(';', 1)[0]?.trim().toLowerCase()
  if (mediaType !== 'application/json') return plain(415, 'content type must be application/json')

  let envelope
  try {
    envelope = await request.json()
  } catch {
    return plain(400, 'body is not JSON')
  }
  if (!isRecord(envelope) || envelope.type !== 'client-request'
    || typeof envelope.rpcId !== 'string' || envelope.rpcId.length === 0) {
    return plain(400, 'invalid client-request envelope')
  }
  if (envelope.method !== ENDPOINT) return plain(404, 'unknown endpoint')

  const rpcId = envelope.rpcId
  const payload = isRecord(envelope.payload) ? envelope.payload : {}
  let outcome
  try {
    outcome = await dispatch(payload, custody)
  } catch (error) {
    outcome = {
      error: {
        code: isStableCode(error?.code) ? error.code : 'portfolio/cs-failed',
        message: errorText(error),
      },
    }
  }
  return framed(rpcId, outcome)
}

/**
 * Route one validated payload to its operation.
 * @param payload - the Client's action payload.
 * @returns a success or failure connection result.
 */
async function dispatch(payload, custody) {
  if (payload.action === 'snapshot') return snapshot(custody)
  if (payload.action === 'decide') return decide(payload)
  if (payload.action === 'defer') return defer(payload)
  if (payload.action === 'custody.list') return custodyList(custody)
  if (payload.action === 'custody.attach') return custodyAttach(payload, custody)
  if (payload.action === 'custody.update') return custodyUpdate(payload, custody)
  if (payload.action === 'custody.release') return custodyRelease(payload, custody)
  if (payload.action === 'custody.log') return custodyLog(payload, custody)
  return failure('portfolio/bad-request', 'unknown action; expected snapshot, decide, defer or custody.*')
}

/**
 * List custodied sessions plus the newest audit rows.
 * @param custody - custody controller.
 * @returns the custody snapshot.
 */
async function custodyList(custody) {
  const [entries, log] = await Promise.all([
    custody.store.list(),
    readCustodyLog(custodyLogPath(), CUSTODY_LOG_LIMIT),
  ])
  return { ok: true, value: { entries, log } }
}

/**
 * Attach one session to the Captain.
 * @param payload - `{session_id, project_id, autonomy, auto_approve_tools}`.
 * @param custody - custody controller.
 * @returns the stored entry.
 */
async function custodyAttach(payload, custody) {
  const sessionId = requireSessionId(payload.session_id)
  const entry = await custody.store.attach({
    session_id: sessionId,
    source: payload.source,
    project_id: payload.project_id,
    autonomy: payload.autonomy,
    auto_approve_tools: payload.auto_approve_tools,
    notify: payload.notify,
  })
  return { ok: true, value: entry }
}

/**
 * Update one custody policy.
 * @param payload - `{session_id, autonomy, auto_approve_tools, project_id, notify}`.
 * @param custody - custody controller.
 * @returns the stored entry.
 */
async function custodyUpdate(payload, custody) {
  const sessionId = requireSessionId(payload.session_id)
  const entry = await custody.store.update(sessionId, {
    source: payload.source,
    autonomy: payload.autonomy,
    auto_approve_tools: payload.auto_approve_tools,
    project_id: payload.project_id,
    notify: payload.notify,
  })
  return { ok: true, value: entry }
}

/**
 * Release one custody entry.
 * @param payload - `{session_id}`.
 * @param custody - custody controller.
 * @returns whether an entry was removed.
 */
async function custodyRelease(payload, custody) {
  const sessionId = requireSessionId(payload.session_id)
  const released = await custody.store.release(sessionId)
  return { ok: true, value: { released } }
}

/**
 * Read the newest audit rows.
 * @param payload - optional `{limit}`.
 * @param custody - custody controller.
 * @returns the bounded rows, newest first.
 */
async function custodyLog(payload, custody) {
  const limit = Number.isInteger(payload.limit) ? Math.min(Math.max(payload.limit, 1), CUSTODY_LOG_LIMIT) : 20
  const entries = await readCustodyLog(custodyLogPath(), limit)
  return { ok: true, value: { entries } }
}

/**
 * Read today, backlog and due in parallel. Backlog/due failures are reported per
 * branch; a failed today view fails the whole snapshot because the focus line
 * has no source.
 * @returns the snapshot result.
 */
async function snapshot(custody) {
  const [today, backlog, due, custodyEntries, custodyLog] = await Promise.allSettled([
    execCsJson(['today', '--peek', '--json']),
    execCsJson(['backlog', '--json']),
    execCsJson(['due', '--json']),
    custody.store.list(),
    readCustodyLog(custodyLogPath(), 20),
  ])
  const errors = {}
  const custodyValue = {
    entries: custodyEntries.status === 'fulfilled' ? custodyEntries.value : [],
    log: custodyLog.status === 'fulfilled' ? custodyLog.value : [],
    error: custodyEntries.status === 'rejected' ? errorText(custodyEntries.reason) : null,
  }
  const claudeValue = { events: [], error: null }
  try {
    claudeValue.events = activeClaudeEvents(readClaudeEvents(claudeEventsPath(), 200))
  } catch (error) {
    claudeValue.error = errorText(error)
  }
  if (today.status === 'rejected') {
    errors.today = csMessage(today.reason)
    return failure('portfolio/snapshot-failed', errors.today, { errors, custody: custodyValue, claude: claudeValue })
  }
  if (backlog.status === 'rejected') errors.backlog = csMessage(backlog.reason)
  if (due.status === 'rejected') errors.due = csMessage(due.reason)
  return {
    ok: true,
    value: {
      today: today.value,
      backlog: backlog.status === 'fulfilled' ? backlog.value : null,
      due: due.status === 'fulfilled' ? due.value : null,
      errors,
      custody: custodyValue,
      claude: claudeValue,
    },
  }
}

/**
 * Record a human decision after re-reading the card from the backlog. An R3 card
 * is refused unless the Client explicitly confirmed.
 * @param payload - `{id, option_id, note, confirm_r3}`.
 * @returns the decision result.
 */
async function decide(payload) {
  const id = requiresDecisionId(payload.id)
  const optionId = requiresOptionId(payload.option_id)
  const note = optionalText(payload.note, 'note')
  const confirmR3 = payload.confirm_r3 === true

  const backlog = await execCsJson(['backlog', '--json'])
  const card = findOpenCard(backlog, id)
  if (card === null) {
    return failure('portfolio/not-found', `decision ${id} is not open or deferred; refresh the list`, { id })
  }
  if (card.risk_class === 'R3' && !confirmR3) {
    return failure(
      'portfolio/r3-confirm-required',
      `decision ${id} is R3; a human must confirm before it can be recorded`,
      { id },
    )
  }
  const args = ['decide', id, optionId]
  if (note !== undefined) args.push('--note', note)
  args.push('--json')
  const result = await execCsJson(args)
  return { ok: true, value: result }
}

/**
 * Defer a card after validating the timestamp shape (the CLI parses the value).
 * @param payload - `{id, until, reason}`.
 * @returns the defer result.
 */
async function defer(payload) {
  const id = requiresDecisionId(payload.id)
  const until = requiresUntil(payload.until)
  const reason = optionalText(payload.reason, 'reason')
  const args = ['defer', id, '--until', until]
  if (reason !== undefined) args.push('--reason', reason)
  args.push('--json')
  const result = await execCsJson(args)
  return { ok: true, value: result }
}

/**
 * Validate and return a decision id.
 * @param value - unknown payload member.
 * @returns the id.
 */
function requiresDecisionId(value) {
  if (typeof value !== 'string' || !DECISION_ID.test(value)) {
    throw new CsError('portfolio/bad-request', 'id must match ^D-[A-Za-z0-9._-]+$')
  }
  return value
}

/**
 * Validate and return an option id.
 * @param value - unknown payload member.
 * @returns the id.
 */
function requiresOptionId(value) {
  if (typeof value !== 'string' || !OPTION_ID.test(value)) {
    throw new CsError('portfolio/bad-request', 'option_id must match ^[A-Za-z0-9._-]+$')
  }
  return value
}

/**
 * Validate an optional free-text field.
 * @param value - unknown payload member.
 * @param field - field name for the refusal.
 * @returns the trimmed text, or undefined when absent/empty.
 */
function optionalText(value, field) {
  if (value === null || value === undefined) return undefined
  if (typeof value !== 'string') throw new CsError('portfolio/bad-request', `${field} must be a string`)
  const text = value.trim()
  if (text.length > MAX_NOTE_LENGTH) {
    throw new CsError('portfolio/bad-request', `${field} must be at most ${String(MAX_NOTE_LENGTH)} characters`)
  }
  return text.length === 0 ? undefined : text
}

/**
 * Validate the defer timestamp without re-implementing the CLI's parser.
 * @param value - unknown payload member.
 * @returns the timestamp string.
 */
function requiresUntil(value) {
  if (typeof value !== 'string') throw new CsError('portfolio/bad-request', 'until must be a string')
  const text = value.trim()
  if (text.length === 0 || text.length > MAX_UNTIL_LENGTH || CONTROL_CHARACTER.test(text)) {
    throw new CsError('portfolio/bad-request', `until must be 1..${String(MAX_UNTIL_LENGTH)} printable characters`)
  }
  return text
}

/**
 * Find one card in the backlog's open/deferred list.
 * @param backlog - `cs backlog --json` output.
 * @param id - decision id.
 * @returns the card, or null when it left the open/deferred set.
 */
function findOpenCard(backlog, id) {
  const open = isRecord(backlog) && Array.isArray(backlog.open) ? backlog.open : []
  return open.find(card => isRecord(card) && card.id === id) ?? null
}

/** Binary candidates, in contract order: CS_BIN, PATH, release build. */
let resolvedBin

/**
 * Run `cs` with an argument array and parse its JSON envelope.
 * @param args - CLI arguments, without the binary.
 * @returns the parsed JSON output.
 */
async function execCsJson(args) {
  const candidates = resolvedBin === undefined
    ? csCandidates()
    : [resolvedBin]
  let lastError
  for (const bin of candidates) {
    try {
      const { stdout } = await execFileAsync(bin, args, {
        timeout: CS_TIMEOUT_MS,
        maxBuffer: CS_MAX_BUFFER,
        encoding: 'utf8',
        windowsHide: true,
      })
      let parsed
      try {
        parsed = JSON.parse(stdout)
      } catch {
        throw new CsError('portfolio/cs-failed', `cs returned non-JSON output: ${truncate(stdout, 300)}`)
      }
      resolvedBin = bin
      return parsed
    } catch (error) {
      lastError = error
      // A missing candidate (CS_BIN unset on PATH, or no release build) falls
      // through to the next one; a real CLI failure is reported as-is.
      if (error?.code === 'ENOENT' || error?.code === 'EACCES') continue
      throw toCsError(error)
    }
  }
  throw toCsError(lastError)
}

/** @returns the ordered binary candidates without duplicates. */
function csCandidates() {
  const candidates = []
  const configured = typeof process.env.CS_BIN === 'string' ? process.env.CS_BIN.trim() : ''
  if (configured !== '') candidates.push(configured)
  candidates.push('cs')
  candidates.push(join(homedir(), 'Projects', 'portfolio', 'target', 'release', 'cs'))
  return [...new Set(candidates)]
}

/**
 * Translate an execFile rejection into a stable business failure.
 * @param error - the rejection value.
 * @returns the CsError to throw.
 */
function toCsError(error) {
  if (error instanceof CsError) return error
  if (error?.killed === true || typeof error?.signal === 'string') {
    return new CsError('portfolio/timeout', `cs did not finish within ${String(CS_TIMEOUT_MS / 1000)}s`)
  }
  if (error?.code === 'ENOENT') {
    return new CsError('portfolio/cs-missing', 'cs was not found; set CS_BIN to the portfolio CLI')
  }
  return new CsError('portfolio/cs-failed', csMessage(error))
}

/**
 * @param error - a rejection value.
 * @returns the most useful message (`cs` writes diagnostics to stderr).
 */
function csMessage(error) {
  if (error instanceof CsError) return error.message
  if (isRecord(error)) {
    if (typeof error.stderr === 'string' && error.stderr.trim() !== '') return truncate(error.stderr.trim(), 600)
    if (typeof error.message === 'string' && error.message !== '') return truncate(error.message, 600)
  }
  return truncate(String(error), 600)
}

/** @param code - unknown code. @returns whether it is one of ours. */
function isStableCode(code) {
  return typeof code === 'string' && (code.startsWith('portfolio/') || code.startsWith('custody/'))
}

/** @param text - arbitrary text. @param max - maximum length. @returns clipped text. */
function truncate(text, max) {
  return text.length <= max ? text : `${text.slice(0, max)}…`
}

/**
 * @param rpcId - caller correlation id to echo.
 * @param result - connection result envelope body.
 * @returns a JSON response carrying the `server-response` envelope.
 */
function framed(rpcId, result) {
  return new Response(JSON.stringify({ type: 'server-response', rpcId, result }), {
    status: 200,
    headers: { 'content-type': 'application/json' },
  })
}

/**
 * @param code - stable business failure code shown by the Client.
 * @param message - diagnostic message.
 * @param details - structured failure facts.
 * @returns a failed connection result.
 */
function failure(code, message, details = {}) {
  return { ok: false, error: { code, message, details } }
}

/**
 * @param status - HTTP status for a carrier-level refusal.
 * @param message - plain-text body.
 * @returns the refusal response.
 */
function plain(status, message) {
  return new Response(message, { status, headers: { 'content-type': 'text/plain; charset=utf-8' } })
}

/** @param value - unknown JSON value. @returns whether it is a plain object. */
function isRecord(value) {
  return typeof value === 'object' && value !== null && !Array.isArray(value)
}

/** @param error - rejected value. @returns a readable message. */
function errorText(error) {
  return error instanceof Error ? error.message : String(error)
}
