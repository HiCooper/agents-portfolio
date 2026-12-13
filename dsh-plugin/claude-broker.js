/**
 * Local decision broker for Claude Code write-back.
 *
 * The Claude Code hook connects to a Unix socket and waits for one semantic
 * decision. The broker checks the custody policy, runs the same low-risk
 * question/approval policy used by the DSH Captain, and returns either:
 *
 *   { decision: 'answer', answers: { '<question>': '<label>' }, reason }
 *   { decision: 'allow', reason }
 *   { decision: 'escalate', reason }
 *
 * Escalation is always safe: the hook prints nothing and Claude Code shows its
 * normal question/permission UI. The broker never executes project actions.
 */

import { chmodSync, existsSync, mkdirSync, unlinkSync } from 'node:fs'
import { createServer } from 'node:net'
import { dirname } from 'node:path'

import { appendClaudeEvent } from './claude-events.js'
import {
  appendCustodyLog,
  readLlmText,
  shouldEscalateQuestions,
} from './custody.js'

/** Model call budget for one Claude decision. */
const MODEL_TIMEOUT_MS = 8_000
/** One socket request's lifetime. */
const SOCKET_TIMEOUT_MS = 20_000
const MAX_REQUEST_BYTES = 128 * 1024
const MAX_TEXT = 6_000

/**
 * @param value - candidate.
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
function text(value, max = 500) {
  if (typeof value !== 'string') return ''
  const trimmed = value.trim()
  return trimmed.length <= max ? trimmed : `${trimmed.slice(0, max)}…`
}

/**
 * Parse the question decision protocol.
 * @param raw - model text.
 * @returns `{decision:'answer', answers, reason}` or `{decision:'escalate', reason}`.
 */
export function parseClaudeQuestionDecision(raw) {
  let value
  try {
    value = JSON.parse(raw)
  } catch {
    throw new Error('captain: model output is not one JSON object')
  }
  if (!isRecord(value)) throw new Error('captain: model output is not an object')
  const reason = text(value.reason, 500)
  if (value.decision === 'escalate') return { decision: 'escalate', reason }
  if (value.decision !== 'answer' || !Array.isArray(value.answers)) {
    throw new Error('captain: model output must answer or escalate')
  }
  return { decision: 'answer', answers: value.answers, reason }
}

/**
 * Validate the model's answers against the exact Claude question batch.
 * @param questions - normalized questions.
 * @param decision - parsed model decision.
 * @returns `{ '<question text>': '<label>' }`, or null.
 */
export function claudeAnswerForQuestions(questions, decision) {
  if (!isRecord(decision) || decision.decision !== 'answer' || !Array.isArray(decision.answers)) return null
  if (!Array.isArray(questions) || questions.length === 0) return null
  if (decision.answers.length !== questions.length) return null
  const byQuestion = new Map()
  for (const question of questions) {
    if (!isRecord(question) || typeof question.question !== 'string') return null
    byQuestion.set(question.question, question)
  }
  const answers = {}
  for (const item of decision.answers) {
    if (!isRecord(item) || typeof item.question !== 'string' || answers[item.question] !== undefined) return null
    const question = byQuestion.get(item.question)
    if (question === undefined) return null
    const selected = Array.isArray(item.selected) ? item.selected : []
    const labels = Array.isArray(question.options)
      ? question.options.filter(option => isRecord(option) && typeof option.label === 'string').map(option => option.label)
      : []
    if (selected.length !== 1 || !labels.includes(selected[0])) return null
    answers[item.question] = selected[0]
  }
  return Object.keys(answers).length === questions.length ? answers : null
}

/**
 * Parse the permission decision protocol.
 * @param raw - model text.
 * @returns `{decision:'allow'|'escalate', reason}`.
 */
export function parseClaudeApprovalDecision(raw) {
  let value
  try {
    value = JSON.parse(raw)
  } catch {
    throw new Error('captain: model output is not one JSON object')
  }
  if (!isRecord(value)) throw new Error('captain: model output is not an object')
  const reason = text(value.reason, 500)
  if (value.decision === 'allow' && value.risk === 'low') return { decision: 'allow', reason }
  return { decision: 'escalate', reason }
}

/** Fixed question policy for Claude Code. */
const QUESTION_POLICY = `You are the Captain, a bounded proxy for the human owner of a software project.
You may answer a pending Claude Code question only when it is a low-risk, reversible, project-local clarification or choice.
Escalate (do not answer) when the question involves production, deployment, release, migration, deletion of pre-existing data, external sends, credentials or secrets, permissions, spending, product tradeoffs, scope or contract changes, irreversible actions, or when evidence is insufficient.
Choose only labels offered by the question. Never invent an option.
Return exactly one JSON object and nothing else:
{"decision":"answer","answers":[{"question":"<exact question text>","selected":["<offered label>"]}],"reason":"<short>"}
or
{"decision":"escalate","reason":"<short>"}
Answer every question exactly once.`

/** Fixed permission policy for the explicit tool allowlist. */
const APPROVAL_POLICY = `You are the Captain, a bounded proxy for the human owner of a software project.
Decide whether to allow exactly one pending tool call once. Allow only when the action is low-risk, reversible, project-local, and clearly inside the current task. Escalate anything involving production, deployment, migration, deletion of pre-existing data, external sends, credentials, permissions, spending, product tradeoffs, or uncertain effects.
Return exactly one JSON object and nothing else:
{"decision":"allow","risk":"low","reason":"<short>"}
or
{"decision":"escalate","risk":"medium|high","reason":"<short>"}`

/**
 * Create the broker and its socket server.
 * @param options - context, custody store, socket path, event/log paths.
 * @returns the broker.
 */
export function createClaudeBroker({
  ctx,
  store,
  socketPath,
  eventFile,
  logFile,
}) {
  let cachedRoute
  let cachedAt = 0
  let server = null

  /**
   * Resolve the Captain model route from the DSH default catalog.
   * @returns `{provider, model}` or null.
   */
  async function resolveRoute() {
    if (cachedRoute !== undefined && Date.now() - cachedAt < 60_000) return cachedRoute
    try {
      const catalog = await ctx.sessionController?.modelCatalog?.()
      const route = catalog?.default
      if (isRecord(route) && text(route.provider) !== '' && text(route.model) !== '') {
        cachedRoute = { provider: route.provider, model: route.model }
        cachedAt = Date.now()
        return cachedRoute
      }
    } catch {
      // Fall through to escalation.
    }
    return null
  }

  /**
   * Run one auxiliary model call with a strict budget.
   * @param route - provider/model.
   * @param system - system prompt.
   * @param input - user JSON.
   * @returns the model text.
   */
  async function askModel(route, system, input) {
    if (!ctx.llm || typeof ctx.llm.stream !== 'function') throw new Error('captain: LLM service is unavailable')
    const controller = new AbortController()
    const timer = setTimeout(() => controller.abort(new Error('captain: model timeout')), MODEL_TIMEOUT_MS)
    try {
      const stream = ctx.llm.stream({
        provider: route.provider,
        model: route.model,
        system,
        messages: [{ role: 'user', content: [{ type: 'text', text: input }] }],
        temperature: 0,
        purpose: 'portfolio-captain-claude',
        signal: controller.signal,
      })
      return await readLlmText(stream)
    } finally {
      clearTimeout(timer)
    }
  }

  /**
   * Decide one normalized question event.
   * @param event - normalized hook event.
   * @param entry - custody entry.
   * @returns the semantic decision.
   */
  async function decideQuestion(event, entry) {
    if (shouldEscalateQuestions(event.questions)) {
      await appendCustodyLog(logFile, {
        session_id: event.session_id,
        project_id: entry.project_id,
        source: 'claude',
        kind: 'question',
        action: 'escalated',
        reason: 'deterministic safety gate',
        questions: Array.isArray(event.questions) ? event.questions.length : 0,
      })
      return { decision: 'escalate', reason: 'safety gate' }
    }
    const route = await resolveRoute()
    if (route === null) {
      await appendCustodyLog(logFile, {
        session_id: event.session_id,
        project_id: entry.project_id,
        source: 'claude',
        kind: 'question',
        action: 'escalated',
        reason: 'no model route',
      })
      return { decision: 'escalate', reason: 'no model route' }
    }
    try {
      const raw = await askModel(route, QUESTION_POLICY, JSON.stringify({
        cwd: event.cwd,
        questions: event.questions,
      }))
      const parsed = parseClaudeQuestionDecision(raw)
      if (parsed.decision !== 'answer') {
        await appendCustodyLog(logFile, {
          session_id: event.session_id,
          project_id: entry.project_id,
          source: 'claude',
          kind: 'question',
          action: 'escalated',
          reason: parsed.reason || 'model escalated',
        })
        return { decision: 'escalate', reason: parsed.reason }
      }
      const answers = claudeAnswerForQuestions(event.questions, parsed)
      if (answers === null) {
        await appendCustodyLog(logFile, {
          session_id: event.session_id,
          project_id: entry.project_id,
          source: 'claude',
          kind: 'question',
          action: 'escalated',
          reason: 'model answer failed validation',
        })
        return { decision: 'escalate', reason: 'invalid answer' }
      }
      await appendCustodyLog(logFile, {
        session_id: event.session_id,
        project_id: entry.project_id,
        source: 'claude',
        kind: 'question',
        action: 'answered',
        reason: parsed.reason || '',
        questions: event.questions.length,
      })
      return { decision: 'answer', answers, reason: parsed.reason || '' }
    } catch (error) {
      await appendCustodyLog(logFile, {
        session_id: event.session_id,
        project_id: entry.project_id,
        source: 'claude',
        kind: 'question',
        action: 'escalated',
        reason: error instanceof Error ? error.message.slice(0, 500) : String(error).slice(0, 500),
      })
      return { decision: 'escalate', reason: 'model failed' }
    }
  }

  /**
   * Decide one normalized permission event.
   * @param event - normalized hook event.
   * @param entry - custody entry.
   * @returns the semantic decision.
   */
  async function decidePermission(event, entry) {
    const tool = typeof event.tool_name === 'string' ? event.tool_name : ''
    if (!entry.auto_approve_tools.includes(tool)) {
      await appendCustodyLog(logFile, {
        session_id: event.session_id,
        project_id: entry.project_id,
        source: 'claude',
        kind: 'approval',
        action: 'escalated',
        tool,
      })
      return { decision: 'escalate', reason: 'tool is not allowlisted' }
    }
    const route = await resolveRoute()
    if (route === null) {
      await appendCustodyLog(logFile, {
        session_id: event.session_id,
        project_id: entry.project_id,
        source: 'claude',
        kind: 'approval',
        action: 'escalated',
        tool,
        reason: 'no model route',
      })
      return { decision: 'escalate', reason: 'no model route' }
    }
    try {
      const raw = await askModel(route, APPROVAL_POLICY, JSON.stringify({
        cwd: event.cwd,
        tool_name: tool,
        action: event.message,
      }))
      const parsed = parseClaudeApprovalDecision(raw)
      if (parsed.decision !== 'allow') {
        await appendCustodyLog(logFile, {
          session_id: event.session_id,
          project_id: entry.project_id,
          source: 'claude',
          kind: 'approval',
          action: 'escalated',
          tool,
          reason: parsed.reason || 'model escalated',
        })
        return { decision: 'escalate', reason: parsed.reason }
      }
      appendClaudeEvent(eventFile, {
        id: `${event.session_id}:permission-resolved:${tool}:${String(Date.now())}`,
        ts: Date.now(),
        type: 'permission-resolved',
        session_id: event.session_id,
        tool_name: tool,
      })
      await appendCustodyLog(logFile, {
        session_id: event.session_id,
        project_id: entry.project_id,
        source: 'claude',
        kind: 'approval',
        action: 'allowed',
        tool,
        reason: parsed.reason || '',
      })
      return { decision: 'allow', reason: parsed.reason || '' }
    } catch (error) {
      await appendCustodyLog(logFile, {
        session_id: event.session_id,
        project_id: entry.project_id,
        source: 'claude',
        kind: 'approval',
        action: 'escalated',
        tool,
        reason: error instanceof Error ? error.message.slice(0, 500) : String(error).slice(0, 500),
      })
      return { decision: 'escalate', reason: 'model failed' }
    }
  }

  /**
   * Decide one event under the attached Claude custody policy.
   * @param event - normalized hook event.
   * @returns the semantic decision.
   */
  async function decide(event) {
    if (!isRecord(event) || typeof event.session_id !== 'string') {
      return { decision: 'escalate', reason: 'invalid event' }
    }
    let entry
    try {
      entry = await store.get(event.session_id)
    } catch {
      return { decision: 'escalate', reason: 'custody unavailable' }
    }
    if (entry === null || entry.source !== 'claude' || entry.autonomy !== 'L2') {
      return { decision: 'escalate', reason: 'session is not L2 Claude custody' }
    }
    if (event.type === 'question') return decideQuestion(event, entry)
    if (event.type === 'permission') return decidePermission(event, entry)
    return { decision: 'escalate', reason: 'event is not answerable' }
  }

  /**
   * Serve one socket connection.
   * @param socket - incoming connection.
   */
  function handleSocket(socket) {
    let buffer = ''
    let settled = false
    const timer = setTimeout(() => {
      if (settled) return
      settled = true
      socket.destroy()
    }, SOCKET_TIMEOUT_MS)
    const finish = response => {
      if (settled) return
      settled = true
      clearTimeout(timer)
      try {
        socket.end(`${JSON.stringify(response)}\n`)
      } catch {
        // The hook already went away.
      }
    }
    socket.setEncoding('utf8')
    socket.on('data', chunk => {
      buffer += chunk
      if (buffer.length > MAX_REQUEST_BYTES) {
        finish({ decision: 'escalate', reason: 'request too large' })
        return
      }
      const newline = buffer.indexOf('\n')
      if (newline === -1) return
      const line = buffer.slice(0, newline)
      buffer = buffer.slice(newline + 1)
      let request
      try {
        request = JSON.parse(line)
      } catch {
        finish({ decision: 'escalate', reason: 'invalid request' })
        return
      }
      if (!isRecord(request) || request.type !== 'decide') {
        finish({ decision: 'escalate', reason: 'invalid request' })
        return
      }
      void decide(request.event).then(finish, () => finish({ decision: 'escalate', reason: 'broker failed' }))
    })
    socket.on('error', () => {
      settled = true
      clearTimeout(timer)
    })
    socket.on('close', () => {
      settled = true
      clearTimeout(timer)
    })
  }

  return {
    /**
     * Start the Unix socket server. A listen failure leaves write-back disabled
     * and the hook escalates to the normal Claude Code UI.
     * @returns a disposer.
     */
    start() {
      mkdirSync(dirname(socketPath), { recursive: true, mode: 0o700 })
      try {
        if (existsSync(socketPath)) unlinkSync(socketPath)
      } catch {
        // A stale socket is removed; a live one fails on listen below.
      }
      server = createServer(handleSocket)
      server.on('error', error => {
        ctx.logger?.warn?.(`portfolio: captain socket disabled: ${error instanceof Error ? error.message : String(error)}`)
      })
      server.listen(socketPath, () => {
        try {
          chmodSync(socketPath, 0o600)
        } catch {
          // The directory is already owner-only.
        }
      })
      return () => {
        try {
          server?.close()
        } catch {
          // Best-effort disposal.
        }
        server = null
        try {
          if (existsSync(socketPath)) unlinkSync(socketPath)
        } catch {
          // Best-effort disposal.
        }
      }
    },
    decide,
  }
}

/** Export for tests. */
export const CAPTAIN_BROKER_TIMEOUT_MS = MODEL_TIMEOUT_MS
export const CAPTAIN_SOCKET_TIMEOUT_MS = SOCKET_TIMEOUT_MS
