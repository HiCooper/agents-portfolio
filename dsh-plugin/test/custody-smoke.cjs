/* Custody attach/release smoke for the portfolio-test profile (port 8799). */
const { chromium } = require('playwright')

const TOKEN = process.env.DSH_TOKEN
const URL = `http://127.0.0.1:8799/?token=${TOKEN}`
const SESSION_ID = 'smoke-session-1'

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
    await page.waitForTimeout(1200)

    const custodyTab = page.locator('[role="tab"]').filter({ hasText: /Custody|托管/ }).first()
    await custodyTab.click()
    await page.waitForTimeout(300)

    await page.getByLabel(/Session ID|会话 ID/).fill(SESSION_ID)
    await page.getByLabel(/Autonomy|授权/).selectOption('L2')
    await page.getByRole('button', { name: /^(Attach|托管)$/ }).click()

    const row = page.locator('.dsh-portfolio-custody-row').filter({ hasText: SESSION_ID })
    await row.waitFor({ state: 'visible', timeout: 8000 })
    const rowText = await row.textContent()
    const autonomy = await row.locator('select').inputValue()
    console.log('ATTACHED_ROW', JSON.stringify(rowText))
    console.log('AUTONOMY', autonomy)

    await page.screenshot({ path: '/tmp/portfolio-custody-desktop.png', fullPage: true })

    await row.getByRole('button', { name: /^(Release|解除)$/ }).click()
    await page.waitForTimeout(1200)
    const empty = await page.locator('.dsh-portfolio-custody .dsh-portfolio-empty').textContent().catch(() => null)
    console.log('AFTER_RELEASE', JSON.stringify(empty))
    console.log('ERRORS', JSON.stringify(errors))
  } finally {
    await browser.close()
  }
}

main().catch(error => {
  console.error('CUSTODY_SMOKE_FAILED', error)
  process.exitCode = 1
})
