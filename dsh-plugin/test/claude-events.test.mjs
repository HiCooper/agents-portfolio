import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { mkdtemp, readFile, rm } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'

import {
  activeClaudeEvents,
  appendClaudeEvent,
  claudeNotifyKind,
  createClaudeEventWatcher,
  normalizeHookEvent,
  readClaudeEvents,
} from '../claude-events.js'

/** @returns a disposable temp directory. */
async function tempDir() {
  const dir = await mkdtemp(join(tmpdir(), 'captain-claude-'))
  return {
    dir,
    file: join(dir, 'claude-events.jsonl'),
    async dispose() {
      await rm(dir, { recursive: true, force: true })
    },
  }
}

test('normalizes questions, plans, permissions, denials and idle events', () => {
  const question = normalizeHookEvent({
    session_id: 'claude-1',
    hook_event_name: 'PreToolUse',
    tool_name: 'AskUserQuestion',
    tool_use_id: 'toolu_1',
    cwd: '/Users/xuean/Projects/orders',
    tool_input: {
      questions: [{
        question: 'Which framework?',
        header: 'Framework',
        options: [{ label: 'React' }, { label: 'Vue' }],
        multiSelect: false,
      }],
    },
  }, 1_000)
  assert.equal(question.type, 'question')
  assert.equal(question.session_id, 'claude-1')
  assert.equal(question.questions[0].question, 'Which framework?')
  assert.equal(question.questions[0].options[0].label, 'React')

  const plan = normalizeHookEvent({
    session_id: 'claude-1',
    hook_event_name: 'PreToolUse',
    tool_name: 'ExitPlanMode',
    tool_use_id: 'toolu_2',
    tool_input: { plan: '# Plan\nDo the thing.' },
  }, 1_100)
  assert.equal(plan.type, 'plan')
  assert.match(plan.plan, /Do the thing/)

  const permission = normalizeHookEvent({
    session_id: 'claude-1',
    hook_event_name: 'PermissionRequest',
    tool_name: 'Bash',
    tool_input: { command: 'rm -rf node_modules' },
  }, 1_200)
  assert.equal(permission.type, 'permission')
  assert.match(permission.message, /rm -rf/)

  const writePermission = normalizeHookEvent({
    session_id: 'claude-1',
    hook_event_name: 'PermissionRequest',
    tool_name: 'Write',
    tool_input: { file_path: '/tmp/example.txt', content: 'hello' },
  }, 1_250)
  assert.equal(writePermission.type, 'permission')
  assert.match(writePermission.message, /\/tmp\/example\.txt/)

  const denied = normalizeHookEvent({
    session_id: 'claude-1',
    hook_event_name: 'PermissionDenied',
    tool_name: 'Bash',
  }, 1_300)
  assert.equal(denied.type, 'denied')

  const resolved = normalizeHookEvent({
    session_id: 'claude-1',
    hook_event_name: 'PostToolUse',
    tool_name: 'AskUserQuestion',
    tool_use_id: 'toolu_1',
  }, 1_400)
  assert.equal(resolved.type, 'resolved')

  assert.equal(normalizeHookEvent({ session_id: 'x', hook_event_name: 'Stop' }, 1_500).type, 'idle')
  assert.equal(normalizeHookEvent({ session_id: 'x', hook_event_name: 'Unknown' }, 1_600), null)
  assert.equal(normalizeHookEvent({ hook_event_name: 'Stop' }, 1_700), null)
  assert.equal(normalizeHookEvent({
    session_id: 'x',
    hook_event_name: 'PermissionRequest',
    tool_name: 'AskUserQuestion',
    tool_input: { questions: [] },
  }, 1_800), null)
})

test('active folding resolves questions, denials and idle turns', () => {
  const question = normalizeHookEvent({
    session_id: 's1',
    hook_event_name: 'PreToolUse',
    tool_name: 'AskUserQuestion',
    tool_use_id: 'toolu_1',
    tool_input: { questions: [{ question: 'Which?', options: [{ label: 'A' }, { label: 'B' }] }] },
  }, 1_000)
  const resolved = normalizeHookEvent({
    session_id: 's1',
    hook_event_name: 'PostToolUse',
    tool_name: 'AskUserQuestion',
    tool_use_id: 'toolu_1',
  }, 1_100)
  assert.equal(activeClaudeEvents([question]).length, 1)
  assert.equal(activeClaudeEvents([question, resolved]).length, 0)

  const permission = normalizeHookEvent({
    session_id: 's2',
    hook_event_name: 'PermissionRequest',
    tool_name: 'Bash',
    tool_input: { command: 'rm -rf node_modules' },
  }, 1_200)
  const denied = normalizeHookEvent({
    session_id: 's2',
    hook_event_name: 'PermissionDenied',
    tool_name: 'Bash',
  }, 1_300)
  assert.equal(activeClaudeEvents([permission]).length, 1)
  assert.equal(activeClaudeEvents([permission, denied]).length, 0)

  const idle = normalizeHookEvent({ session_id: 's2', hook_event_name: 'Stop' }, 1_400)
  assert.equal(activeClaudeEvents([permission, idle]).length, 0)

  const plan = normalizeHookEvent({
    session_id: 's3',
    hook_event_name: 'PreToolUse',
    tool_name: 'ExitPlanMode',
    tool_use_id: 'toolu_3',
    tool_input: { plan: 'plan' },
  }, 1_500)
  assert.equal(activeClaudeEvents([plan]).length, 1)

  // A legacy permission row for a question tool is ignored.
  assert.equal(activeClaudeEvents([{
    id: 'legacy',
    ts: 1_600,
    type: 'permission',
    session_id: 's4',
    tool_name: 'AskUserQuestion',
  }]).length, 0)
})

test('event file append, read and watcher notify only attached Claude sessions', async () => {
  const fixture = await tempDir()
  try {
    const first = normalizeHookEvent({
      session_id: 'claude-1',
      hook_event_name: 'PermissionRequest',
      tool_name: 'Bash',
      tool_input: { command: 'npm test' },
    }, 1_000)
    appendClaudeEvent(fixture.file, first)
    const events = readClaudeEvents(fixture.file, 10)
    assert.equal(events.length, 1)
    assert.equal(events[0].session_id, 'claude-1')

    const sent = []
    const store = {
      async get(id) {
        if (id === 'claude-1') return { session_id: 'claude-1', source: 'claude', notify: true }
        if (id === 'claude-2') return { session_id: 'claude-2', source: 'claude', notify: false }
        if (id === 'dsh-1') return { session_id: 'dsh-1', source: 'dsh', notify: true }
        return null
      },
    }
    const watcher = createClaudeEventWatcher({
      file: fixture.file,
      store,
      notify: kind => sent.push(kind),
      intervalMs: 60_000,
    })
    await watcher.scan() // seed: existing event is not replayed
    assert.deepEqual(sent, [])

    appendClaudeEvent(fixture.file, normalizeHookEvent({
      session_id: 'claude-1',
      hook_event_name: 'PreToolUse',
      tool_name: 'AskUserQuestion',
      tool_use_id: 'toolu_9',
      tool_input: { questions: [{ question: 'Pick', options: [{ label: 'A' }] }] },
    }, 2_000))
    appendClaudeEvent(fixture.file, normalizeHookEvent({
      session_id: 'claude-2',
      hook_event_name: 'PermissionRequest',
      tool_name: 'Bash',
      tool_input: { command: 'npm test' },
    }, 2_100))
    appendClaudeEvent(fixture.file, normalizeHookEvent({
      session_id: 'dsh-1',
      hook_event_name: 'PermissionRequest',
      tool_name: 'Bash',
      tool_input: { command: 'npm test' },
    }, 2_200))
    await watcher.scan()
    assert.deepEqual(sent, ['question'])
    assert.equal(claudeNotifyKind({ type: 'permission' }), 'approval')
  } finally {
    await fixture.dispose()
  }
})

test('the hook script appends one event from stdin without stdout', async () => {
  const fixture = await tempDir()
  try {
    const payload = JSON.stringify({
      session_id: 'claude-hook',
      hook_event_name: 'PreToolUse',
      tool_name: 'AskUserQuestion',
      tool_use_id: 'toolu_hook',
      cwd: '/tmp/project',
      tool_input: { questions: [{ question: 'Continue?', options: [{ label: 'Yes' }] }] },
    })
    const hookPath = fileURLToPath(new URL('../../scripts/claude-captain-hook.mjs', import.meta.url))
    const stdout = execFileSync(process.execPath, [hookPath], {
      input: payload,
      encoding: 'utf8',
      env: { ...process.env, PORTFOLIO_CLAUDE_EVENTS: fixture.file },
    })
    assert.equal(stdout, '')
    const rows = (await readFile(fixture.file, 'utf8')).trim().split('\n')
    assert.equal(rows.length, 1)
    const event = JSON.parse(rows[0])
    assert.equal(event.type, 'question')
    assert.equal(event.session_id, 'claude-hook')
  } finally {
    await fixture.dispose()
  }
})
