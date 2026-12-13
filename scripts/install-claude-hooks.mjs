#!/usr/bin/env node
/**
 * Install or remove the read-only Captain hooks in Claude Code settings.
 *
 * The merge is deliberately narrow: only entries whose command contains this
 * repository's hook path are touched. Every other setting and hook is preserved.
 *
 * Usage:
 *   node scripts/install-claude-hooks.mjs
 *   node scripts/install-claude-hooks.mjs --uninstall
 *
 * Set CLAUDE_SETTINGS_FILE to test against a copy instead of ~/.claude/settings.json.
 */
import { copyFileSync, existsSync, readFileSync, renameSync, writeFileSync } from 'node:fs'
import { homedir } from 'node:os'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const repoRoot = resolve(dirname(fileURLToPath(import.meta.url)), '..')
const hookPath = join(repoRoot, 'scripts', 'claude-captain-hook.mjs')
const settingsPath = process.env.CLAUDE_SETTINGS_FILE?.trim() || join(homedir(), '.claude', 'settings.json')
const uninstall = process.argv.includes('--uninstall')

/** Events that carry the read-only attention feed. */
const EVENTS = [
  { name: 'PermissionRequest', timeout: 20 },
  { name: 'PermissionDenied', timeout: 5 },
  { name: 'PreToolUse', matcher: 'AskUserQuestion|ExitPlanMode', timeout: 20 },
  { name: 'PostToolUse', matcher: 'AskUserQuestion|ExitPlanMode', timeout: 5 },
  { name: 'Stop', timeout: 5 },
  { name: 'Interrupt', timeout: 5 },
  { name: 'SessionStart', timeout: 5 },
  { name: 'SessionEnd', timeout: 5 },
]

/** Absolute Node executable; the hook path travels through `args` (exec form). */
const command = process.execPath

/**
 * @param value - unknown value.
 * @returns whether it is a plain object.
 */
function isRecord(value) {
  return typeof value === 'object' && value !== null && !Array.isArray(value)
}

/**
 * Remove every entry that runs this repository's hook.
 * @param value - hooks event array.
 * @returns a cleaned array.
 */
function withoutOurHooks(value) {
  if (!Array.isArray(value)) return []
  const cleaned = []
  for (const entry of value) {
    if (!isRecord(entry) || !Array.isArray(entry.hooks)) {
      cleaned.push(entry)
      continue
    }
    const hooks = entry.hooks.filter(hook => !(isRecord(hook)
      && ((typeof hook.command === 'string' && hook.command.includes(hookPath))
        || (Array.isArray(hook.args)
          && hook.args.some(arg => typeof arg === 'string' && arg.includes(hookPath))))))
    if (hooks.length > 0) cleaned.push({ ...entry, hooks })
  }
  return cleaned
}

/**
 * @param event - event config.
 * @returns the hook entry to append.
 */
function ourEntry(event) {
  return {
    ...(event.matcher === undefined ? {} : { matcher: event.matcher }),
    hooks: [{
      type: 'command',
      command,
      args: [hookPath],
      timeout: event.timeout ?? 5,
    }],
  }
}

let settings = {}
if (existsSync(settingsPath)) {
  try {
    settings = JSON.parse(readFileSync(settingsPath, 'utf8'))
  } catch (error) {
    console.error(`cannot parse ${settingsPath}: ${error instanceof Error ? error.message : String(error)}`)
    process.exitCode = 1
  }
}
if (process.exitCode === 1) process.exit()

if (!isRecord(settings)) {
  console.error(`${settingsPath} must contain one JSON object`)
  process.exit(1)
}

const hooks = isRecord(settings.hooks) ? { ...settings.hooks } : {}
for (const event of EVENTS) {
  const kept = withoutOurHooks(hooks[event.name])
  hooks[event.name] = uninstall ? kept : [...kept, ourEntry(event)]
  if (hooks[event.name].length === 0) delete hooks[event.name]
}
settings.hooks = hooks

if (existsSync(settingsPath)) {
  const stamp = new Date().toISOString().replaceAll(/[:.]/gu, '-')
  const backup = `${settingsPath}.bak-${stamp}`
  copyFileSync(settingsPath, backup)
  console.log(`backup: ${backup}`)
}
writeFileSync(settingsPath, `${JSON.stringify(settings, null, 2)}\n`, { mode: 0o600 })
console.log(`${uninstall ? 'removed' : 'installed'} Captain hooks in ${settingsPath}`)
