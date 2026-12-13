import assert from 'node:assert/strict'
import { mkdtemp, readFile, rm } from 'node:fs/promises'
import { createServer } from 'node:net'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test } from 'node:test'

import {
  claudeAnswerForQuestions,
  createClaudeBroker,
  parseClaudeApprovalDecision,
  parseClaudeQuestionDecision,
} from '../claude-broker.js'
import { createCustodyStore } from '../custody.js'
import { outputFor, requestDecision } from '../claude-hook.js'

/** @returns a disposable fixture. */
async function fixture() {
  const dir = await mkdtemp(join(tmpdir(), 'captain-broker-'))
  return {
    dir,
    eventFile: join(dir, 'events.jsonl'),
    logFile: join(dir, 'log.jsonl'),
    socketPath: join(dir, 'captain.sock'),
    store: createCustodyStore({ file: join(dir, 'custody.json') }),
    async dispose() {
      await rm(dir, { recursive: true, force: true })
    },
  }
}

/** @param questionAnswer - text returned for a question prompt. */
function fakeCtx(questionAnswer, approvalAnswer = '{}') {
  return {
    sessionController: {
      async modelCatalog() {
        return { default: { provider: 'test-provider', model: 'test-model' } }
      },
    },
    llm: {
      stream({ system }) {
        const answer = system.includes('Decide whether') ? approvalAnswer : questionAnswer
        return (async function* stream() {
          yield { type: 'text-delta', index: 0, text: answer }
          yield { type: 'finish', reason: { kind: 'stop' } }
        })()
      },
    },
  }
}

/** A safe single-select Claude question. */
const QUESTION_EVENT = {
  type: 'question',
  session_id: 'claude-1',
  cwd: '/Users/xuean/Projects/orders',
  tool_name: 'AskUserQuestion',
  tool_use_id: 'toolu_1',
  questions: [{
    question: 'Which test command should run?',
    header: 'Test',
    options: [{ label: 'pnpm test' }, { label: 'npm test' }],
    multiSelect: false,
  }],
}

const PERMISSION_EVENT = {
  type: 'permission',
  session_id: 'claude-1',
  cwd: '/Users/xuean/Projects/orders',
  tool_name: 'Bash',
  message: 'npm test',
  questions: [],
}

test('question decisions are validated against offered labels', () => {
  const parsed = parseClaudeQuestionDecision(JSON.stringify({
    decision: 'answer',
    answers: [{ question: 'Which test command should run?', selected: ['pnpm test'] }],
    reason: 'repo uses pnpm',
  }))
  assert.deepEqual(claudeAnswerForQuestions(QUESTION_EVENT.questions, parsed), {
    'Which test command should run?': 'pnpm test',
  })
  assert.equal(claudeAnswerForQuestions(QUESTION_EVENT.questions, {
    decision: 'answer',
    answers: [{ question: 'Which test command should run?', selected: ['yarn test'] }],
  }), null)
  assert.equal(claudeAnswerForQuestions(QUESTION_EVENT.questions, {
    decision: 'answer',
    answers: [{ question: 'Which test command should run?', selected: ['pnpm test', 'npm test'] }],
  }), null)
  assert.equal(parseClaudeApprovalDecision('{"decision":"allow","risk":"low"}').decision, 'allow')
  assert.equal(parseClaudeApprovalDecision('{"decision":"allow","risk":"high"}').decision, 'escalate')
  assert.throws(() => parseClaudeQuestionDecision('nope'))
})

test('broker answers a low-risk question under Claude L2 and audits it', async () => {
  const state = await fixture()
  try {
    await state.store.attach({ session_id: 'claude-1', source: 'claude', autonomy: 'L2' })
    const broker = createClaudeBroker({
      ctx: fakeCtx(JSON.stringify({
        decision: 'answer',
        answers: [{ question: 'Which test command should run?', selected: ['pnpm test'] }],
        reason: 'repo uses pnpm',
      })),
      store: state.store,
      socketPath: state.socketPath,
      eventFile: state.eventFile,
      logFile: state.logFile,
    })
    const decision = await broker.decide(QUESTION_EVENT)
    assert.deepEqual(decision, {
      decision: 'answer',
      answers: { 'Which test command should run?': 'pnpm test' },
      reason: 'repo uses pnpm',
    })
    const log = await readFile(state.logFile, 'utf8')
    assert.match(log, /"action":"answered"/)
    assert.match(log, /"source":"claude"/)
  } finally {
    await state.dispose()
  }
})

test('broker escalates unsafe questions, L1 sessions and non-allowlisted tools', async () => {
  const state = await fixture()
  try {
    await state.store.attach({ session_id: 'claude-1', source: 'claude', autonomy: 'L2' })
    await state.store.attach({ session_id: 'claude-2', source: 'claude', autonomy: 'L1' })
    const broker = createClaudeBroker({
      ctx: fakeCtx('{}', '{}'),
      store: state.store,
      socketPath: state.socketPath,
      eventFile: state.eventFile,
      logFile: state.logFile,
    })
    const unsafe = {
      ...QUESTION_EVENT,
      questions: [{ question: 'Should I deploy to production?', options: [{ label: 'Yes' }] }],
    }
    assert.equal((await broker.decide(unsafe)).decision, 'escalate')
    assert.equal((await broker.decide({ ...QUESTION_EVENT, session_id: 'claude-2' })).decision, 'escalate')
    assert.equal((await broker.decide(PERMISSION_EVENT)).decision, 'escalate')
    assert.equal((await broker.decide({ ...QUESTION_EVENT, session_id: 'missing' })).decision, 'escalate')
  } finally {
    await state.dispose()
  }
})

test('allowlisted permissions allow only with a low-risk model decision', async () => {
  const state = await fixture()
  try {
    await state.store.attach({
      session_id: 'claude-1',
      source: 'claude',
      autonomy: 'L2',
      auto_approve_tools: ['Bash'],
    })
    const broker = createClaudeBroker({
      ctx: fakeCtx('{}', JSON.stringify({ decision: 'allow', risk: 'low', reason: 'runs tests' })),
      store: state.store,
      socketPath: state.socketPath,
      eventFile: state.eventFile,
      logFile: state.logFile,
    })
    const decision = await broker.decide(PERMISSION_EVENT)
    assert.equal(decision.decision, 'allow')
    const events = (await readFile(state.eventFile, 'utf8')).trim().split('\n').map(line => JSON.parse(line))
    assert.ok(events.some(event => event.type === 'permission-resolved' && event.tool_name === 'Bash'))
    const log = await readFile(state.logFile, 'utf8')
    assert.match(log, /"action":"allowed"/)
  } finally {
    await state.dispose()
  }
})

test('hook output maps question and permission decisions to Claude Code JSON', () => {
  const input = {
    tool_name: 'AskUserQuestion',
    tool_input: { questions: QUESTION_EVENT.questions },
  }
  const event = { ...QUESTION_EVENT }
  const questionOutput = outputFor(input, event, {
    decision: 'answer',
    answers: { 'Which test command should run?': 'pnpm test' },
  })
  assert.equal(questionOutput.hookSpecificOutput.hookEventName, 'PreToolUse')
  assert.equal(questionOutput.hookSpecificOutput.permissionDecision, 'allow')
  assert.deepEqual(questionOutput.hookSpecificOutput.updatedInput.answers, {
    'Which test command should run?': 'pnpm test',
  })
  assert.deepEqual(questionOutput.hookSpecificOutput.updatedInput.questions, QUESTION_EVENT.questions)

  const permissionOutput = outputFor(
    { tool_name: 'Bash', tool_input: { command: 'npm test' } },
    { ...PERMISSION_EVENT },
    { decision: 'allow' },
  )
  assert.equal(permissionOutput.hookSpecificOutput.hookEventName, 'PermissionRequest')
  assert.equal(permissionOutput.hookSpecificOutput.decision.behavior, 'allow')
  assert.deepEqual(permissionOutput.hookSpecificOutput.decision.updatedInput, { command: 'npm test' })

  assert.equal(outputFor(input, event, { decision: 'escalate' }), null)
})

test('broker socket serves a request and the hook client reads it', async () => {
  const state = await fixture()
  try {
    await state.store.attach({
      session_id: 'claude-1',
      source: 'claude',
      autonomy: 'L2',
      auto_approve_tools: ['Bash'],
    })
    const broker = createClaudeBroker({
      ctx: fakeCtx(
        JSON.stringify({
          decision: 'answer',
          answers: [{ question: 'Which test command should run?', selected: ['pnpm test'] }],
        }),
        JSON.stringify({ decision: 'allow', risk: 'low' }),
      ),
      store: state.store,
      socketPath: state.socketPath,
      eventFile: state.eventFile,
      logFile: state.logFile,
    })
    const dispose = broker.start()
    try {
      await new Promise(resolve => setTimeout(resolve, 100))
      const decision = await requestDecision(QUESTION_EVENT, { socketPath: state.socketPath, timeoutMs: 2_000 })
      assert.equal(decision.decision, 'answer')
      assert.equal(decision.answers['Which test command should run?'], 'pnpm test')
    } finally {
      dispose()
    }
  } finally {
    await state.dispose()
  }
})

test('requestDecision escalates when the socket is missing', async () => {
  const decision = await requestDecision(QUESTION_EVENT, {
    socketPath: '/tmp/captain-missing-socket',
    timeoutMs: 500,
  })
  assert.equal(decision, null)
})

test('a fake broker server can answer the hook client', async () => {
  const state = await fixture()
  const server = createServer(socket => {
    let buffer = ''
    socket.setEncoding('utf8')
    socket.on('data', chunk => {
      buffer += chunk
      if (!buffer.includes('\n')) return
      const request = JSON.parse(buffer.slice(0, buffer.indexOf('\n')))
      assert.equal(request.type, 'decide')
      assert.equal(request.event.session_id, 'claude-1')
      socket.end(`${JSON.stringify({ decision: 'answer', answers: { 'Which test command should run?': 'pnpm test' } })}\n`)
    })
  })
  try {
    await new Promise((resolve, reject) => {
      server.once('error', reject)
      server.listen(state.socketPath, resolve)
    })
    const decision = await requestDecision(QUESTION_EVENT, { socketPath: state.socketPath, timeoutMs: 2_000 })
    assert.equal(decision.answers['Which test command should run?'], 'pnpm test')
  } finally {
    await new Promise(resolve => server.close(resolve))
    await state.dispose()
  }
})
