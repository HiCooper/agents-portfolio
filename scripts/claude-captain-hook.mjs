#!/usr/bin/env node
/**
 * Claude Code hook entry point.
 *
 * The logic lives in `dsh-plugin/claude-hook.js`: it appends the attention
 * event, asks the local Captain broker for an L2 decision, and maps that
 * decision to Claude Code's hook JSON. Any failure prints nothing and exits 0,
 * leaving the normal question/permission UI intact.
 */
import { readFileSync } from 'node:fs'

import { processHookInput } from '../dsh-plugin/claude-hook.js'

let input = null
try {
  input = JSON.parse(readFileSync(0, 'utf8'))
} catch {
  process.exitCode = 0
}

if (input !== null) {
  try {
    const output = await processHookInput(input)
    if (output !== null) process.stdout.write(JSON.stringify(output))
  } catch {
    // Never surface hook diagnostics to Claude Code.
  }
}
process.exitCode = 0
