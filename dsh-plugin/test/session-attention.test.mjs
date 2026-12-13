import assert from 'node:assert/strict'
import { test } from 'node:test'

/**
 * Load the browser bundle in Node. The bundle registers itself on
 * `window.__ModuleLoader__`; capture the factory and call it with a tiny React
 * stub. Only the pure attention helpers are exercised.
 */
async function loadInternals() {
  let registration
  const React = {
    createElement: () => null,
    useState: () => [null, () => {}],
    useEffect: () => {},
    useRef: () => ({ current: null }),
    useCallback: fn => fn,
    useMemo: fn => fn(),
    useSyncExternalStore: () => null,
  }
  globalThis.window = {
    __ModuleLoader__: {
      load(value) {
        registration = value
      },
    },
  }
  const url = new URL('../client.js', import.meta.url).href
  await import(url)
  assert.ok(registration, 'client.js registered a factory')
  const plugin = registration.factory(specifier => {
    if (specifier === 'react') return React
    throw new Error(`unexpected require(${specifier})`)
  })
  return plugin.__internals
}

const internals = await loadInternals()
const {
  collectSessionCandidates,
  assembleAttention,
  projectForPath,
  highestPendingKind,
} = internals

/** @returns a client-shaped Session list snapshot. */
function sessionsOf(rows) {
  const byId = {}
  for (const row of rows) byId[row.id] = row
  return { ids: rows.map(row => row.id), byId }
}

function row(id, extra = {}) {
  return {
    id,
    title: `Session ${id}`,
    displayTitle: `Session ${id}`,
    running: false,
    blank: false,
    updatedAt: 1_000,
    ...extra,
  }
}

test('filters archived/blank/subagent/no-agent rows, keeps 30 newest', () => {
  const rows = []
  for (let index = 0; index < 40; index += 1) {
    rows.push(row(`s${String(index)}`, { updatedAt: 10_000 - index }))
  }
  rows[0] = row('s0', { updatedAt: 10_000 })
  rows[1] = row('s1', { updatedAt: 9_999, blank: true })
  rows[2] = row('s2', { updatedAt: 9_998, origin: 'subagent' })
  rows[3] = row('s3', { updatedAt: 9_997, agentAvailable: false })
  const sessions = sessionsOf(rows)
  const workspaces = { items: [], archivedSessionIds: ['s0', 's4'] }

  const candidates = collectSessionCandidates(sessions, workspaces)
  assert.equal(candidates.length, internals.ATTENTION_LIMIT)
  const ids = candidates.map(candidate => candidate.sessionId)
  for (const excluded of ['s0', 's1', 's2', 's3', 's4']) {
    assert.ok(!ids.includes(excluded), `${excluded} is filtered out`)
  }
  assert.equal(ids[0], 's5')
  assert.equal(ids[ids.length - 1], 's34')
})

test('kind priority covers approval/question/other and empty state', () => {
  assert.equal(highestPendingKind(['other', 'question']), 'question')
  assert.equal(highestPendingKind(['question', 'approval']), 'approval')
  assert.equal(highestPendingKind(['other']), 'other')
  assert.equal(highestPendingKind([]), null)
  assert.equal(highestPendingKind(null), null)

  const candidate = { sessionId: 'a', summary: row('a') }
  const states = new Map([
    ['a', { pendingInput: ['other', 'approval', 'question'] }],
  ])
  const items = assembleAttention([candidate], states, { items: [], archivedSessionIds: [] }, [])
  assert.equal(items.length, 1, 'one row per session despite several inputs')
  assert.equal(items[0].kind, 'approval')

  const empty = assembleAttention(
    [candidate],
    new Map([['a', { pendingInput: [] }]]),
    { items: [], archivedSessionIds: [] },
    [],
  )
  assert.equal(empty.length, 0)
})

test('sorts approval before question before other, newest first within a kind', () => {
  const candidates = [
    { sessionId: 'a1', summary: row('a1', { updatedAt: 10 }) },
    { sessionId: 'a2', summary: row('a2', { updatedAt: 20 }) },
    { sessionId: 'q1', summary: row('q1', { updatedAt: 30 }) },
    { sessionId: 'o1', summary: row('o1', { updatedAt: 40 }) },
  ]
  const states = new Map([
    ['a1', { pendingInput: ['approval'] }],
    ['a2', { pendingInput: ['approval'] }],
    ['q1', { pendingInput: ['question'] }],
    ['o1', { pendingInput: ['other'] }],
  ])
  const items = assembleAttention(candidates, states, { items: [], archivedSessionIds: [] }, [])
  assert.deepEqual(items.map(item => item.sessionId), ['a2', 'a1', 'q1', 'o1'])
})

test('maps workspace, title fallbacks, project equality and nested cwd', () => {
  const workspaces = {
    items: [
      { path: '/proj/orders/', title: '订单服务', sessionIds: ['a'] },
      { path: '/proj/plain', title: 'Plain', sessionIds: ['b'] },
    ],
    archivedSessionIds: [],
  }
  const projects = [
    { id: 'orders', name: '订单服务', workspace: '/proj/orders' },
    { id: 'nested', name: '订单子目录', workspace: '/proj/orders/sub' },
  ]

  const a = assembleAttention(
    [{ sessionId: 'a', summary: row('a', { title: '  实现订单接口  ', cwd: '/elsewhere' }) }],
    new Map([['a', { pendingInput: ['approval'] }]]),
    workspaces,
    projects,
  )[0]
  assert.equal(a.title, '实现订单接口')
  assert.equal(a.workspace, '/proj/orders/')
  assert.equal(a.workspaceTitle, '订单服务')
  assert.equal(a.projectId, 'orders')
  assert.equal(a.projectName, '订单服务')

  // No workspace membership: cwd basename becomes the workspace/title fallback.
  const b = assembleAttention(
    [{ sessionId: 'b', summary: row('b', { title: '', cwd: '/proj/orders/sub/work' }) }],
    new Map([['b', { pendingInput: ['question'] }]]),
    { items: [], archivedSessionIds: [] },
    projects,
  )[0]
  assert.equal(b.title, 'work')
  assert.equal(b.workspaceTitle, 'work')
  assert.equal(b.projectId, 'nested')
  assert.equal(b.projectName, '订单子目录')

  // Unregistered path keeps the row with a null project.
  const c = assembleAttention(
    [{ sessionId: 'c', summary: row('c', { title: '', cwd: '/tmp/secret' }) }],
    new Map([['c', { pendingInput: ['other'] }]]),
    { items: [], archivedSessionIds: [] },
    projects,
  )[0]
  assert.equal(c.projectId, null)
  assert.equal(c.projectName, null)
  assert.equal(c.workspace, '/tmp/secret')
  assert.equal(c.title, 'secret')

  // Nothing to name: the UI localizes the untitled fallback.
  const d = assembleAttention(
    [{ sessionId: 'd', summary: row('d', { title: '', cwd: '' }) }],
    new Map([['d', { pendingInput: ['other'] }]]),
    { items: [], archivedSessionIds: [] },
    projects,
  )[0]
  assert.equal(d.title, null)
  assert.equal(d.workspace, null)
})

test('project matching is canonical and picks the longest ancestor', () => {
  const projects = [
    { id: 'parent', name: 'Parent', workspace: '/proj/orders/' },
    { id: 'child', name: 'Child', workspace: '/proj/orders/sub' },
  ]
  assert.deepEqual(projectForPath('/proj/orders', projects), { projectId: 'parent', projectName: 'Parent' })
  assert.deepEqual(projectForPath('/proj/orders/sub/file', projects), { projectId: 'child', projectName: 'Child' })
  assert.deepEqual(projectForPath('/proj/orders-other', projects), { projectId: null, projectName: null })
  assert.deepEqual(projectForPath('', projects), { projectId: null, projectName: null })
})
