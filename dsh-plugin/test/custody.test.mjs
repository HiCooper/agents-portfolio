import assert from 'node:assert/strict'
import { mkdtemp, readFile, rm, writeFile } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test } from 'node:test'

import {
  CustodyError,
  answerForQuestions,
  createCustodyController,
  createCustodyStore,
  createEscalationNotifier,
  parseApprovalDecision,
  parseQuestionDecision,
  readLlmText,
  shouldEscalateQuestions,
} from '../custody.js'

/** @returns a disposable custody store rooted in a fresh temp directory. */
async function tempStore() {
  const dir = await mkdtemp(join(tmpdir(), 'captain-custody-'))
  return {
    dir,
    file: join(dir, 'custody.json'),
    log: join(dir, 'custody-log.jsonl'),
    store: createCustodyStore({ file: join(dir, 'custody.json') }),
    async dispose() {
      await rm(dir, { recursive: true, force: true })
    },
  }
}

test('custody store attaches, updates and releases sessions', async () => {
  const fixture = await tempStore()
  try {
    assert.deepEqual(await fixture.store.list(), [])

    const attached = await fixture.store.attach({
      session_id: 'session-1',
      project_id: 'orders',
      autonomy: 'L1',
    })
    assert.equal(attached.session_id, 'session-1')
    assert.equal(attached.project_id, 'orders')
    assert.equal(attached.autonomy, 'L1')
    assert.deepEqual(attached.auto_approve_tools, [])
    assert.equal(attached.notify, true)
    assert.equal((await fixture.store.get('session-1')).session_id, 'session-1')

    const updated = await fixture.store.update('session-1', {
      autonomy: 'L2',
      auto_approve_tools: ['bash', 'bash'],
      notify: false,
    })
    assert.equal(updated.autonomy, 'L2')
    assert.deepEqual(updated.auto_approve_tools, ['bash'])
    assert.equal(updated.notify, false)
    assert.equal(updated.attached_at, attached.attached_at)

    assert.equal(await fixture.store.release('session-1'), true)
    assert.equal(await fixture.store.release('session-1'), false)
    assert.equal(await fixture.store.get('session-1'), null)
  } finally {
    await fixture.dispose()
  }
})

test('custody store rejects invalid policy and a corrupt file', async () => {
  const fixture = await tempStore()
  try {
    await assert.rejects(
      fixture.store.attach({ session_id: 'bad id\n', autonomy: 'L1' }),
      error => error instanceof CustodyError && error.code === 'custody/bad-request',
    )
    await assert.rejects(
      fixture.store.attach({ session_id: 'session-1', autonomy: 'L9' }),
      error => error instanceof CustodyError && error.code === 'custody/bad-request',
    )
    await assert.rejects(
      fixture.store.attach({ session_id: 'session-1', notify: 'yes' }),
      error => error instanceof CustodyError && error.code === 'custody/bad-request',
    )
    await writeFile(fixture.file, '{not json', 'utf8')
    await assert.rejects(
      fixture.store.list(),
      error => error instanceof CustodyError && error.code === 'custody/corrupt',
    )
  } finally {
    await fixture.dispose()
  }
})

test('escalation notifications respect the per-kind cooldown and the per-session switch', () => {
  let clock = 0
  const sent = []
  const notifier = createEscalationNotifier({
    send: kind => sent.push(kind),
    cooldownMs: 1_000,
    now: () => clock,
  })
  assert.equal(notifier.notify({ sessionId: 's1', kind: 'question', entry: {} }), true)
  assert.equal(notifier.notify({ sessionId: 's1', kind: 'question', entry: {} }), false)
  clock = 1_001
  assert.equal(notifier.notify({ sessionId: 's1', kind: 'question', entry: {} }), true)
  assert.equal(notifier.notify({ sessionId: 's1', kind: 'approval', entry: {} }), true)
  assert.equal(notifier.notify({ sessionId: 's2', kind: 'question', entry: { notify: false } }), false)
  assert.deepEqual(sent, ['question', 'question', 'approval'])
})

test('deterministic gate escalates approvals, plans, multi-select and hard terms', () => {
  const safe = [{ id: 'q', question: 'Which test command should I run?', options: [{ label: 'pnpm test' }] }]
  assert.equal(shouldEscalateQuestions(safe), false)
  assert.equal(shouldEscalateQuestions([{ ...safe[0], intent: { kind: 'plan-review', approve: 'ok' } }]), true)
  assert.equal(shouldEscalateQuestions([{ ...safe[0], intent: { kind: 'approval', approve: 'ok', reject: 'no' } }]), true)
  assert.equal(shouldEscalateQuestions([{ ...safe[0], multiSelect: true }]), true)
  assert.equal(shouldEscalateQuestions([{ id: 'q', question: 'Should I deploy to production now?' }]), true)
  assert.equal(shouldEscalateQuestions([{ id: 'q', question: '先部署到线上吗？' }]), true)
  assert.equal(shouldEscalateQuestions([]), true)
})

test('question decision parsing and answer validation are strict', () => {
  const questions = [{
    id: 'q1',
    question: 'Which package manager?',
    options: [{ label: 'pnpm' }, { label: 'npm' }],
  }]
  const parsed = parseQuestionDecision(JSON.stringify({
    decision: 'answer',
    answers: [{ id: 'q1', selected: ['pnpm'] }],
    reason: 'repo uses pnpm',
  }))
  assert.deepEqual(answerForQuestions(questions, parsed), { answers: [{ id: 'q1', selected: ['pnpm'] }] })
  assert.equal(answerForQuestions(questions, { decision: 'answer', answers: [{ id: 'q1', selected: ['yarn'] }] }), null)
  assert.equal(answerForQuestions(questions, { decision: 'answer', answers: [{ id: 'q1', selected: ['pnpm', 'npm'] }] }), null)
  assert.equal(answerForQuestions(questions, { decision: 'answer', answers: [] }), null)
  assert.equal(parseQuestionDecision('{"decision":"escalate","reason":"needs owner"}').decision, 'escalate')
  assert.throws(() => parseQuestionDecision('not json'))
})

test('free-text questions accept a custom answer only when no options exist', () => {
  const questions = [{ id: 'q1', question: 'Which branch should I read the version from?' }]
  assert.deepEqual(
    answerForQuestions(questions, { decision: 'answer', answers: [{ id: 'q1', selected: [], custom: 'main' }] }),
    { answers: [{ id: 'q1', selected: [], custom: 'main' }] },
  )
  assert.equal(
    answerForQuestions(questions, { decision: 'answer', answers: [{ id: 'q1', selected: ['main'] }] }),
    null,
  )
})

test('LLM stream assembly requires a clean stop and bounded text', async () => {
  async function* clean() {
    yield { type: 'block-start', index: 0, blockType: 'text' }
    yield { type: 'text-delta', index: 0, text: 'hello ' }
    yield { type: 'text-delta', index: 0, text: 'world' }
    yield { type: 'finish', reason: { kind: 'stop' } }
  }
  assert.equal(await readLlmText(clean()), 'hello world')

  async function* broken() {
    yield { type: 'text-delta', index: 0, text: 'x' }
    yield { type: 'finish', reason: { kind: 'error', failure: { code: 'x', message: 'x' } } }
  }
  await assert.rejects(readLlmText(broken()))

  async function* open() {
    yield { type: 'text-delta', index: 0, text: 'x' }
  }
  await assert.rejects(readLlmText(open()))
})

/** Build a fake host context for controller tests. */
function fakeCtx(answer) {
  const session = {
    requestHeader: () => ({ config: { provider: 'test-provider', model: 'test-model' } }),
    snapshotEvents: () => [
      { type: 'user/message', data: { content: [{ type: 'text', text: 'Please pick a package manager.' }] } },
      { type: 'assistant/message', data: { message: { content: [{ type: 'text', text: 'Which one?' }] } } },
      { type: 'tool/call', data: { callId: 'call-1', name: 'bash', arguments: '{"command":"ls"}' } },
    ],
  }
  return {
    sessions: { get: id => (id === 'session-1' ? session : undefined) },
    llm: {
      stream() {
        return (async function* stream() {
          yield { type: 'text-delta', index: 0, text: answer }
          yield { type: 'finish', reason: { kind: 'stop' } }
        })()
      },
    },
  }
}

test('L2 controller answers a low-risk question and audits it', async () => {
  const fixture = await tempStore()
  try {
    await fixture.store.attach({ session_id: 'session-1', autonomy: 'L2' })
    const ctx = fakeCtx(JSON.stringify({
      decision: 'answer',
      answers: [{ id: 'q1', selected: ['pnpm'] }],
      reason: 'repo uses pnpm',
    }))
    const sent = []
    const controller = createCustodyController(ctx, {
      store: fixture.store,
      logFile: fixture.log,
      notify: kind => sent.push(kind),
    })
    const request = {
      agent: { session: { id: 'session-1' } },
      questions: [{ id: 'q1', question: 'Which package manager?', options: [{ label: 'pnpm' }, { label: 'npm' }] }],
    }
    const answer = await controller.handleQuestion(request, () => 'NEXT')
    assert.deepEqual(answer, { answers: [{ id: 'q1', selected: ['pnpm'] }] })
    assert.deepEqual(sent, [])
    const log = await readFile(fixture.log, 'utf8')
    assert.match(log, /"action":"answered"/)
  } finally {
    await fixture.dispose()
  }
})

test('L1 and unsafe questions delegate, and model failures fail closed', async () => {
  const fixture = await tempStore()
  try {
    const sent = []
    const l1 = createCustodyController(fakeCtx('{}'), {
      store: fixture.store,
      logFile: fixture.log,
      notify: kind => sent.push(kind),
    })
    await fixture.store.attach({ session_id: 'session-1', autonomy: 'L1' })
    const request = {
      agent: { session: { id: 'session-1' } },
      questions: [{ id: 'q1', question: 'Which package manager?', options: [{ label: 'pnpm' }] }],
    }
    assert.equal(await l1.handleQuestion(request, () => 'NEXT'), 'NEXT')
    assert.deepEqual(sent, ['question'])

    // The same session/kind is inside the five-minute notification window.
    sent.length = 0
    await fixture.store.update('session-1', { autonomy: 'L2' })
    assert.equal(
      await l1.handleQuestion({
        ...request,
        questions: [{ id: 'q1', question: 'Should I deploy to production?' }],
      }, () => 'NEXT'),
      'NEXT',
    )
    assert.deepEqual(sent, [], 'same session/question is coalesced')

    const broken = {
      sessions: { get: () => undefined },
      llm: { stream() { throw new Error('no route') } },
    }
    const controller = createCustodyController(broken, {
      store: fixture.store,
      logFile: fixture.log,
      notify: () => {},
    })
    assert.equal(await controller.handleQuestion(request, () => 'NEXT'), 'NEXT')
  } finally {
    await fixture.dispose()
  }
})

test('per-session notify=false suppresses escalation notifications', async () => {
  const fixture = await tempStore()
  try {
    await fixture.store.attach({ session_id: 'session-2', autonomy: 'L1', notify: false })
    const sent = []
    const controller = createCustodyController(fakeCtx('{}'), {
      store: fixture.store,
      logFile: fixture.log,
      notify: kind => sent.push(kind),
    })
    const request = {
      agent: { session: { id: 'session-2' } },
      questions: [{ id: 'q1', question: 'Which test command?', options: [{ label: 'pnpm test' }] }],
    }
    assert.equal(await controller.handleQuestion(request, () => 'NEXT'), 'NEXT')
    assert.deepEqual(sent, [])
  } finally {
    await fixture.dispose()
  }
})

test('approvals are delegated unless the exact tool is allowlisted and the model allows', async () => {
  const fixture = await tempStore()
  try {
    await fixture.store.attach({ session_id: 'session-1', autonomy: 'L2' })
    const sent = []
    const delegated = createCustodyController(fakeCtx('{}'), {
      store: fixture.store,
      logFile: fixture.log,
      notify: kind => sent.push(kind),
    })
    const request = { agent: { session: { id: 'session-1' } }, toolName: 'bash', callId: 'call-1', reason: 'ls' }
    assert.equal(await delegated.handleApproval(request, () => 'NEXT'), 'NEXT')
    assert.deepEqual(sent, ['approval'])

    await fixture.store.update('session-1', { auto_approve_tools: ['bash'] })
    const allowed = createCustodyController(
      fakeCtx(JSON.stringify({ decision: 'allow', risk: 'low', reason: 'read-only ls' })),
      { store: fixture.store, logFile: fixture.log, notify: () => {} },
    )
    assert.equal(await allowed.handleApproval(request, () => 'NEXT'), 'allowed-once')
    assert.deepEqual(parseApprovalDecision('{"decision":"escalate","risk":"high","reason":"no"}'), {
      decision: 'escalate',
      reason: 'no',
    })
  } finally {
    await fixture.dispose()
  }
})
