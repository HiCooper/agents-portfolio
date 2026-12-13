/*
 * Manual live verification: attach a session as L2, ask a question, observe the
 * Captain, then delete the session again.
 *
 * Run against a SECOND web-profile instance on another port (for example 8800),
 * never the live 3080 process. It creates one temporary session in the shared
 * DSH store and deletes it through @local/session-delete at the end.
 */
const { readFile } = require('node:fs/promises')
const { dirname, join } = require('node:path')
const { chromium } = require('playwright')

const TOKEN = process.env.DSH_TOKEN
const PORT = process.env.DSH_PORT ?? '8800'
const CUSTODY_FILE = process.env.PORTFOLIO_CUSTODY_FILE ?? '/tmp/portfolio-custody-test.json'
const LOG = process.env.PORTFOLIO_CUSTODY_LOG_FILE ?? join(dirname(CUSTODY_FILE), 'custody-log.jsonl')
const URL = `http://127.0.0.1:${PORT}/?token=${TOKEN}`

async function readLog() {
  try {
    const raw = await readFile(LOG, 'utf8')
    return raw.split('\n').filter(Boolean).map(line => JSON.parse(line))
  } catch {
    return []
  }
}

async function waitForDecision(sessionId, timeoutMs) {
  const deadline = Date.now() + timeoutMs
  while (Date.now() < deadline) {
    const rows = await readLog()
    const hit = rows.find(row => row.session_id === sessionId
      && (row.action === 'answered' || row.action === 'escalated' || row.action === 'allowed'))
    if (hit !== undefined) return hit
    await new Promise(resolve => setTimeout(resolve, 1_500))
  }
  return null
}

async function main() {
  const browser = await chromium.launch()
  try {
    const page = await browser.newPage({ viewport: { width: 1280, height: 900 } })
    const errors = []
    page.on('console', message => {
      if (message.type() === 'error') errors.push(`console: ${message.text()}`)
    })
    page.on('pageerror', error => errors.push(`pageerror: ${error.message}`))

    await page.goto(URL, { waitUntil: 'domcontentloaded' })
    await page.waitForLoadState('networkidle').catch(() => {})
    await page.waitForTimeout(2000)

    await page.getByRole('button', { name: /New Session/i }).first().click()
    await page.waitForTimeout(1500)
    const ids = await page.locator('[data-conversation-session]').evaluateAll(
      nodes => nodes.map(node => node.getAttribute('data-conversation-session')).filter(Boolean),
    )
    const sessionId = ids[ids.length - 1]
    console.log('SESSION_ID', sessionId, 'CANDIDATES', JSON.stringify(ids))
    if (!sessionId) throw new Error('no conversation session id')

    await page.getByText(/^(Captain|船长)$/).first().click()
    await page.waitForTimeout(1000)
    await page.locator('[role="tab"]').filter({ hasText: /Custody|托管/ }).first().click()
    await page.waitForTimeout(300)
    await page.getByLabel(/Session ID|会话 ID/).fill(sessionId)
    await page.getByLabel(/Autonomy|授权/).selectOption('L2')
    await page.getByRole('button', { name: /^(Attach|托管)$/ }).click()
    await page.waitForTimeout(1200)
    console.log('CUSTODY_TEXT', JSON.stringify(await page.locator('.dsh-portfolio-custody').textContent().catch(() => '')))

    await page.locator(`[data-row-key="session:${sessionId}"]`).first().click()
    await page.waitForTimeout(800)
    const composer = page.locator('[contenteditable="true"]').first()
    await composer.click()
    await composer.fill(
      'Use the ask_user_question tool to ask me exactly one question: '
      + '"Which test command should run?" with options "pnpm test" and "npm test". '
      + 'Do not do anything else first.',
    )
    await page.keyboard.press('Enter')
    console.log('PROMPT_SENT')

    const decision = await waitForDecision(sessionId, 60_000)
    console.log('DECISION', JSON.stringify(decision))
    const body = await page.locator('body').innerText().catch(() => '')
    console.log('BODY_TAIL', JSON.stringify(body.slice(-1800)))
    console.log('ERRORS', JSON.stringify(errors))
    await page.screenshot({ path: '/tmp/dsh-captain-verify.png', fullPage: true })

    await page.waitForTimeout(5_000)
    const cleanup = await page.evaluate(async id => {
      const response = await fetch('/api/session-delete', {
        method: 'POST',
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify({
          type: 'client-request',
          rpcId: 'verify-cleanup',
          method: 'session-delete',
          payload: { sessionId: id },
        }),
      })
      return { status: response.status, body: await response.text() }
    }, sessionId)
    console.log('CLEANUP', JSON.stringify(cleanup))
  } finally {
    await browser.close()
  }
}

main().catch(error => {
  console.error('VERIFY_FAILED', error)
  process.exitCode = 1
})
