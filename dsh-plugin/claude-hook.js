/**
 * Claude Code hook logic: append the attention event, then ask the local
 * Captain broker for a write-back decision. Kept separate from the executable
 * script so the mapping and socket client are unit-testable.
 *
 * Escalation is always the safe fallback: a missing broker, timeout, malformed
 * decision, or unvalidated answer returns null and the hook prints nothing.
 */

import { createConnection } from 'node:net'

import {
  appendClaudeEvent,
  captainSocketPath,
  claudeEventsPath,
  normalizeHookEvent,
} from './claude-events.js'

const DECISION_TIMEOUT_MS = 12_000
const MAX_RESPONSE_BYTES = 64 * 1024

/**
 * @param value - candidate.
 * @returns whether it is a plain object.
 */
function isRecord(value) {
  return typeof value === 'object' && value !== null && !Array.isArray(value)
}

/**
 * Ask the local broker for one semantic decision.
 * @param event - normalized event.
 * @param options - socket path and timeout.
 * @returns the decision, or null on any failure.
 */
export function requestDecision(event, {
  socketPath = captainSocketPath(),
  timeoutMs = DECISION_TIMEOUT_MS,
} = {}) {
  return new Promise(resolve => {
    let settled = false
    let buffer = ''
    let socket
    const finish = value => {
      if (settled) return
      settled = true
      clearTimeout(timer)
      try {
        socket?.destroy()
      } catch {
        // Best effort.
      }
      resolve(value)
    }
    const timer = setTimeout(() => finish(null), timeoutMs)
    try {
      socket = createConnection(socketPath)
    } catch {
      finish(null)
      return
    }
    socket.setEncoding('utf8')
    socket.on('connect', () => {
      try {
        socket.write(`${JSON.stringify({ type: 'decide', event })}\n`)
      } catch {
        finish(null)
      }
    })
    socket.on('data', chunk => {
      buffer += chunk
      if (buffer.length > MAX_RESPONSE_BYTES) {
        finish(null)
        return
      }
      const newline = buffer.indexOf('\n')
      if (newline === -1) return
      try {
        const value = JSON.parse(buffer.slice(0, newline))
        finish(isRecord(value) ? value : null)
      } catch {
        finish(null)
      }
    })
    socket.on('error', () => finish(null))
    socket.on('close', () => finish(null))
  })
}

/**
 * Build the Claude Code hook output for one accepted decision.
 * @param input - raw hook payload.
 * @param event - normalized event.
 * @param decision - broker decision.
 * @returns the stdout JSON object, or null to escalate.
 */
export function outputFor(input, event, decision) {
  if (!isRecord(decision)) return null
  if (event.type === 'question' && decision.decision === 'answer' && isRecord(decision.answers)) {
    if (!isRecord(input.tool_input)) return null
    if (Object.keys(decision.answers).length === 0) return null
    return {
      hookSpecificOutput: {
        hookEventName: 'PreToolUse',
        permissionDecision: 'allow',
        updatedInput: {
          ...input.tool_input,
          answers: decision.answers,
        },
      },
    }
  }
  if (event.type === 'permission' && decision.decision === 'allow') {
    return {
      hookSpecificOutput: {
        hookEventName: 'PermissionRequest',
        decision: {
          behavior: 'allow',
          ...(isRecord(input.tool_input) ? { updatedInput: input.tool_input } : {}),
        },
      },
    }
  }
  return null
}

/**
 * Process one hook payload: normalize, append, ask the broker, map the output.
 * @param input - parsed hook stdin.
 * @param options - socket and event file overrides.
 * @returns the stdout JSON object, or null.
 */
export async function processHookInput(input, {
  socketPath = captainSocketPath(),
  eventFile = claudeEventsPath(),
} = {}) {
  if (!isRecord(input)) return null
  let event = null
  try {
    event = normalizeHookEvent(input)
    if (event !== null) appendClaudeEvent(eventFile, event)
  } catch {
    // The inbox feed is best-effort; write-back below still has a chance.
  }
  if (event === null || (event.type !== 'question' && event.type !== 'permission')) return null
  const decision = await requestDecision(event, { socketPath })
  return outputFor(input, event, decision)
}
