/**
 * Read-only Claude Code session events.
 *
 * A Claude Code hook appends one normalized JSONL row per attention-worthy
 * event. The DSH Captain reads the tail and renders it as a read-only inbox:
 * it never answers, approves, or writes back into the Claude session.
 */

import {
  appendFileSync,
  existsSync,
  mkdirSync,
  readFileSync,
  renameSync,
  statSync,
  writeFileSync,
} from 'node:fs'
import { homedir } from 'node:os'
import { dirname, join } from 'node:path'

import { createEscalationNotifier } from './custody.js'

/** Keep enough history to resolve a question that is still pending. */
const MAX_EVENTS = 500
/** Compact the append-only file once it crosses this size. */
const MAX_FILE_BYTES = 1_000_000
const MAX_TEXT = 500
const MAX_QUESTION_TEXT = 1_000
const MAX_OPTIONS = 8
const NOTIFICATION_TTL_MS = 10 * 60 * 1000

/**
 * @param value - candidate value.
 * @returns whether it is a plain object.
 */
function isRecord(value) {
  return typeof value === 'object' && value !== null && !Array.isArray(value)
}

/**
 * @param value - candidate string.
 * @param max - maximum length.
 * @returns a bounded string, or ''.
 */
function text(value, max = MAX_TEXT) {
  if (typeof value !== 'string') return ''
  const trimmed = value.trim()
  return trimmed.length <= max ? trimmed : `${trimmed.slice(0, max)}…`
}

/**
 * Resolve the append-only Claude event file.
 * @param env - process environment.
 * @returns the absolute path.
 */
export function claudeEventsPath(env = process.env) {
  const explicit = typeof env.PORTFOLIO_CLAUDE_EVENTS === 'string' ? env.PORTFOLIO_CLAUDE_EVENTS.trim() : ''
  if (explicit !== '') return explicit
  const home = typeof env.DSH_HOME === 'string' && env.DSH_HOME.trim() !== ''
    ? env.DSH_HOME.trim()
    : join(homedir(), '.dsh')
  return join(home, 'portfolio', 'claude-events.jsonl')
}

/**
 * Resolve the local decision socket used by the Claude Code hook for write-back.
 * @param env - process environment.
 * @returns the absolute socket path.
 */
export function captainSocketPath(env = process.env) {
  const explicit = typeof env.PORTFOLIO_CAPTAIN_SOCKET === 'string' ? env.PORTFOLIO_CAPTAIN_SOCKET.trim() : ''
  if (explicit !== '') return explicit
  return join(dirname(claudeEventsPath(env)), 'captain.sock')
}

/**
 * Normalize one raw Claude Code hook payload. Unknown event kinds are dropped.
 * @param input - parsed hook stdin.
 * @param now - millisecond timestamp.
 * @returns the normalized event, or null when it is not attention-worthy.
 */
export function normalizeHookEvent(input, now = Date.now()) {
  if (!isRecord(input)) return null
  const sessionId = text(input.session_id ?? input.sessionId, 200)
  if (sessionId === '') return null
  const eventName = text(input.hook_event_name ?? input.hookEventName ?? input.event, 80)
  const toolName = text(input.tool_name ?? input.toolName, 120)
  const toolInput = isRecord(input.tool_input)
    ? input.tool_input
    : isRecord(input.toolInput) ? input.toolInput : {}
  const toolUseId = text(input.tool_use_id ?? input.toolUseId, 200)

  let type = 'other'
  if (eventName === 'PermissionRequest') type = 'permission'
  else if (eventName === 'PermissionDenied') type = 'denied'
  else if (eventName === 'PreToolUse' && toolName === 'AskUserQuestion') type = 'question'
  else if (eventName === 'PreToolUse' && toolName === 'ExitPlanMode') type = 'plan'
  else if (eventName === 'PostToolUse' && (toolName === 'AskUserQuestion' || toolName === 'ExitPlanMode')) type = 'resolved'
  else if (eventName === 'Stop' || eventName === 'Interrupt' || eventName === 'StopFailure') type = 'idle'
  else if (eventName === 'SessionStart') type = 'started'
  else if (eventName === 'SessionEnd') type = 'ended'
  if (type === 'other') return null
  // AskUserQuestion / ExitPlanMode carry their own PreToolUse event; the
  // permission-request copy is an artifact of the permission flow, not a
  // second decision the owner needs to see.
  if (type === 'permission' && (toolName === 'AskUserQuestion' || toolName === 'ExitPlanMode')) return null

  const rawQuestions = Array.isArray(toolInput.questions) ? toolInput.questions.slice(0, 10) : []
  const questions = rawQuestions
    .filter(isRecord)
    .map(question => ({
      id: text(question.id, 120),
      header: text(question.header, 120),
      question: text(question.question, MAX_QUESTION_TEXT),
      options: Array.isArray(question.options)
        ? question.options.slice(0, MAX_OPTIONS).filter(isRecord).map(option => ({
          label: text(option.label, 160),
          description: text(option.description, 240),
        }))
        : [],
      multiSelect: question.multiSelect === true,
      ...(isRecord(question.intent) ? { intent: question.intent } : {}),
    }))

  const toolSummary = toolName === 'Bash' && typeof toolInput.command === 'string'
    ? toolInput.command
    : JSON.stringify(toolInput)
  const message = text(input.message, MAX_TEXT) || text(toolSummary, MAX_TEXT)
  const plan = text(toolInput.plan, 2_000)
  const notificationType = text(input.notification_type ?? input.notificationType, 80)
  const fingerprint = `${type}\u0000${sessionId}\u0000${toolUseId}\u0000${message}\u0000${String(now)}`
  let hash = 0
  for (let index = 0; index < fingerprint.length; index += 1) {
    hash = (hash * 31 + fingerprint.charCodeAt(index)) >>> 0
  }
  return {
    id: `${sessionId}:${type}:${toolUseId !== '' ? toolUseId : hash.toString(16)}`,
    ts: now,
    type,
    session_id: sessionId,
    cwd: text(input.cwd, 1_000),
    transcript_path: text(input.transcript_path ?? input.transcriptPath, 2_000),
    tool_name: toolName !== '' ? toolName : null,
    tool_use_id: toolUseId !== '' ? toolUseId : null,
    message: message !== '' ? message : null,
    plan: plan !== '' ? plan : null,
    notification_type: notificationType !== '' ? notificationType : null,
    questions,
  }
}

/**
 * Compact an oversized event file, keeping the newest `MAX_EVENTS` rows.
 * @param file - JSONL path.
 */
export function compactClaudeEvents(file) {
  try {
    if (!existsSync(file) || statSync(file).size <= MAX_FILE_BYTES) return
    const lines = readFileSync(file, 'utf8').split('\n').filter(line => line.trim() !== '')
    const kept = lines.slice(-MAX_EVENTS)
    const temporary = `${file}.${String(process.pid)}.${String(Date.now())}.tmp`
    writeFileSync(temporary, kept.length === 0 ? '' : `${kept.join('\n')}\n`, { mode: 0o600 })
    renameSync(temporary, file)
  } catch {
    // A failed compaction must never affect the hook or the session.
  }
}

/**
 * Append one normalized event. The hook calls this synchronously.
 * @param file - JSONL path.
 * @param event - normalized event.
 */
export function appendClaudeEvent(file, event) {
  mkdirSync(dirname(file), { recursive: true, mode: 0o700 })
  appendFileSync(file, `${JSON.stringify(event)}\n`, { mode: 0o600 })
  compactClaudeEvents(file)
}

/**
 * Read the newest event rows.
 * @param file - JSONL path.
 * @param limit - maximum rows.
 * @returns events oldest first.
 */
export function readClaudeEvents(file, limit = 200) {
  try {
    const raw = readFileSync(file, 'utf8')
    const rows = []
    for (const line of raw.split('\n')) {
      const trimmed = line.trim()
      if (trimmed === '') continue
      try {
        const parsed = JSON.parse(trimmed)
        if (isRecord(parsed) && typeof parsed.id === 'string' && typeof parsed.session_id === 'string') {
          rows.push(parsed)
        }
      } catch {
        // A torn last line from a crash is ignored.
      }
    }
    return rows.slice(-limit)
  } catch {
    return []
  }
}

/**
 * Fold the event log into the currently waiting Claude sessions.
 *
 * A question is pending until its matching `resolved` (same tool_use_id) or an
 * `idle`/`ended` for the session. A notification expires after ten minutes.
 * @param events - events oldest first.
 * @param now - millisecond timestamp.
 * @returns pending events newest first.
 */
export function activeClaudeEvents(events, now = Date.now()) {
  const pending = new Map()
  const bucket = sessionId => {
    let map = pending.get(sessionId)
    if (map === undefined) {
      map = new Map()
      pending.set(sessionId, map)
    }
    return map
  }
  for (const event of Array.isArray(events) ? events : []) {
    if (!isRecord(event) || typeof event.session_id !== 'string') continue
    if (event.type === 'permission' && (event.tool_name === 'AskUserQuestion' || event.tool_name === 'ExitPlanMode')) continue
    const session = bucket(event.session_id)
    if (event.type === 'question' || event.type === 'plan') {
      session.set(`q:${event.tool_use_id ?? event.id}`, event)
    } else if (event.type === 'permission') {
      session.set(`p:${event.id}`, event)
    } else if (event.type === 'resolved') {
      session.delete(`q:${event.tool_use_id ?? ''}`)
    } else if (event.type === 'denied' || event.type === 'permission-resolved') {
      const toolName = typeof event.tool_name === 'string' ? event.tool_name : ''
      for (const [key, pendingEvent] of session) {
        if (!key.startsWith('p:')) continue
        if (toolName === '' || pendingEvent.tool_name === toolName) session.delete(key)
      }
    } else if (event.type === 'notification') {
      session.set(`n:${event.id}`, event)
    } else if (event.type === 'idle' || event.type === 'ended' || event.type === 'started') {
      session.clear()
    }
  }
  const active = []
  for (const session of pending.values()) {
    for (const event of session.values()) {
      if (event.type === 'notification' && now - Number(event.ts) > NOTIFICATION_TTL_MS) continue
      active.push(event)
    }
  }
  active.sort((left, right) => Number(right.ts) - Number(left.ts))
  return active
}

/**
 * @param event - pending event.
 * @returns the notification kind used by the Captain.
 */
export function claudeNotifyKind(event) {
  if (event?.type === 'permission') return 'approval'
  if (event?.type === 'question' || event?.type === 'plan') return 'question'
  return null
}

/**
 * Watch the append-only Claude feed and notify for sessions the owner attached
 * as read-only Claude sessions. The first scan seeds without notifying, so a
 * plugin restart does not replay old alerts.
 * @param options - file, custody store, notification sender, poll interval.
 * @returns the watcher.
 */
export function createClaudeEventWatcher({
  file,
  store,
  notify,
  intervalMs = 5_000,
  now = Date.now,
}) {
  const seen = new Set()
  const notifier = createEscalationNotifier({ send: notify, now })
  let seeded = false
  let scanning = false
  let timer = null

  async function scan() {
    if (scanning) return
    scanning = true
    try {
      const events = readClaudeEvents(file, 200)
      if (!seeded) {
        for (const event of events) seen.add(event.id)
        seeded = true
        return
      }
      for (const event of events) {
        if (seen.has(event.id)) continue
        seen.add(event.id)
        while (seen.size > 2_000) {
          const oldest = seen.values().next().value
          if (oldest === undefined) break
          seen.delete(oldest)
        }
        const kind = claudeNotifyKind(event)
        if (kind === null) continue
        let entry
        try {
          entry = await store.get(event.session_id)
        } catch {
          continue
        }
        if (entry === null || entry.source !== 'claude' || entry.notify === false) continue
        notifier.notify({ sessionId: event.session_id, kind, entry })
      }
    } finally {
      scanning = false
    }
  }

  return {
    /**
     * Seed immediately, then poll.
     * @returns a disposer.
     */
    start() {
      void scan()
      timer = setInterval(() => { void scan() }, intervalMs)
      return () => {
        if (timer !== null) clearInterval(timer)
        timer = null
      }
    },
    scan,
  }
}

/** Maximum events returned by a snapshot read. */
export const CLAUDE_EVENT_LIMIT = 200
