/* Read-only Claude Code inbox smoke for the portfolio-test profile (port 8799). */
const { chromium } = require('playwright')

const TOKEN = process.env.DSH_TOKEN
const URL = `http://127.0.0.1:8799/?token=${TOKEN}`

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
    await page.waitForTimeout(1500)
    await page.getByText(/^(Captain|船长)$/).first().click()
    await page.waitForTimeout(1000)

    const claudeTab = page.locator('[role="tab"]').filter({ hasText: /Claude Code/ }).first()
    await claudeTab.click()
    await page.waitForTimeout(500)
    const rows = page.locator('.dsh-portfolio-claude-row')
    console.log('ROWS', await rows.count())
    const questionRow = rows.filter({ hasText: 'Which test command should run?' }).first()
    await questionRow.waitFor({ state: 'visible', timeout: 5000 })
    console.log('QUESTION_ROW', JSON.stringify(await questionRow.textContent()))

    await questionRow.getByRole('button', { name: /Attach \(read-only\)|托管（只读）/ }).click()
    await page.waitForTimeout(1200)
    console.log('AFTER_ATTACH_ROW', JSON.stringify(await questionRow.textContent()))
    console.log('CUSTODY_TAB', JSON.stringify(await page.locator('[role="tab"]').allTextContents()))

    await page.locator('[role="tab"]').filter({ hasText: /Custody|托管/ }).first().click()
    await page.waitForTimeout(500)
    const custodyRow = page.locator('.dsh-portfolio-custody-row').first()
    console.log('CUSTODY_ROW', JSON.stringify(await custodyRow.textContent()))
    await custodyRow.locator('select').selectOption('L2')
    await page.waitForTimeout(1000)
    console.log('AFTER_L2_CUSTODY', JSON.stringify(await custodyRow.textContent()))
    await page.locator('[role="tab"]').filter({ hasText: /Claude Code/ }).first().click()
    await page.waitForTimeout(400)
    console.log('AFTER_L2_CLAUDE', JSON.stringify(await questionRow.textContent()))
    await page.locator('[role="tab"]').filter({ hasText: /Custody|托管/ }).first().click()
    await page.waitForTimeout(400)
    await page.screenshot({ path: '/tmp/portfolio-claude-desktop.png', fullPage: true })

    await custodyRow.getByRole('button', { name: /Release|解除/ }).click()
    await page.waitForTimeout(1000)
    console.log('EMPTY', JSON.stringify(await page.locator('.dsh-portfolio-custody .dsh-portfolio-empty').textContent().catch(() => null)))
    console.log('ERRORS', JSON.stringify(errors))
  } finally {
    await browser.close()
  }
}

main().catch(error => {
  console.error('CLAUDE_SMOKE_FAILED', error)
  process.exitCode = 1
})
