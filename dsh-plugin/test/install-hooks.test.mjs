import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { mkdtemp, readFile, readdir, rm, stat, writeFile } from 'node:fs/promises'
import { join } from 'node:path'
import { tmpdir } from 'node:os'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'

const installer = fileURLToPath(new URL('../../scripts/install-claude-hooks.mjs', import.meta.url))

/** @returns a disposable settings fixture. */
async function fixture() {
  const dir = await mkdtemp(join(tmpdir(), 'captain-hooks-'))
  const file = join(dir, 'settings.json')
  await writeFile(file, JSON.stringify({
    env: { ANTHROPIC_AUTH_TOKEN: 'test-secret' },
    hooks: {
      Stop: [{ hooks: [{ type: 'command', command: 'echo keep' }] }],
    },
  }), { mode: 0o600 })
  return {
    dir,
    file,
    async run(args = []) {
      return execFileSync(process.execPath, [installer, ...args], {
        encoding: 'utf8',
        env: { ...process.env, CLAUDE_SETTINGS_FILE: file },
      })
    },
    async dispose() {
      await rm(dir, { recursive: true, force: true })
    },
  }
}

/** @param settings - parsed settings. @returns entries that run the Captain hook. */
function captainEntries(settings) {
  const found = []
  for (const [event, entries] of Object.entries(settings.hooks ?? {})) {
    for (const entry of entries) {
      for (const hook of entry.hooks ?? []) {
        if (Array.isArray(hook.args) && hook.args.some(arg => String(arg).includes('claude-captain-hook.mjs'))) {
          found.push({ event, matcher: entry.matcher ?? null })
        }
      }
    }
  }
  return found
}

test('installs every read-only hook, preserves settings, then removes only ours', async () => {
  const fixtureState = await fixture()
  try {
    const output = await fixtureState.run()
    assert.match(output, /installed Captain hooks/)
    const installed = JSON.parse(await readFile(fixtureState.file, 'utf8'))
    assert.equal(installed.env.ANTHROPIC_AUTH_TOKEN, 'test-secret')
    assert.ok(installed.hooks.Stop.some(entry => entry.hooks.some(hook => hook.command === 'echo keep')))
    const entries = captainEntries(installed)
    const events = entries.map(entry => entry.event)
    for (const event of ['PermissionRequest', 'PermissionDenied', 'PreToolUse', 'PostToolUse', 'Stop', 'Interrupt', 'SessionStart', 'SessionEnd']) {
      assert.ok(events.includes(event), `${event} installed`)
    }
    const pre = entries.find(entry => entry.event === 'PreToolUse')
    assert.equal(pre.matcher, 'AskUserQuestion|ExitPlanMode')
    const mode = (await stat(fixtureState.file)).mode & 0o777
    assert.equal(mode, 0o600)
    const backups = (await readdir(fixtureState.dir)).filter(name => name.startsWith('settings.json.bak-'))
    assert.equal(backups.length, 1)

    await fixtureState.run(['--uninstall'])
    const removed = JSON.parse(await readFile(fixtureState.file, 'utf8'))
    assert.equal(removed.env.ANTHROPIC_AUTH_TOKEN, 'test-secret')
    assert.deepEqual(captainEntries(removed), [])
    assert.ok(removed.hooks.Stop.some(entry => entry.hooks.some(hook => hook.command === 'echo keep')))
  } finally {
    await fixtureState.dispose()
  }
})
