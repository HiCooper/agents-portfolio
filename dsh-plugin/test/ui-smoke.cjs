/* UI smoke for the Captain page in the portfolio-test profile (port 8799). */
const { chromium } = require('playwright')

const TOKEN = process.env.DSH_TOKEN
const URL = `http://127.0.0.1:8799/?token=${TOKEN}`

async function main() {
  const browser = await chromium.launch()
  const page = await browser.newPage({ viewport: { width: 1280, height: 900 } })
  const errors = []
  page.on('console', message => {
    if (message.type() === 'error') errors.push(`console: ${message.text()}`)
  })
  page.on('pageerror', error => errors.push(`pageerror: ${error.message}`))

  await page.goto(URL, { waitUntil: 'domcontentloaded' })
  await page.waitForLoadState('networkidle').catch(() => {})
  await page.waitForTimeout(2500)

  const labels = await page.locator('button').evaluateAll(nodes => nodes.map(node => node.textContent?.trim()).filter(Boolean))
  console.log('BUTTONS', JSON.stringify(labels.slice(0, 40)))

  const captain = page.getByText(/^(Captain|船长)$/).first()
  await captain.waitFor({ state: 'visible', timeout: 15000 })
  await captain.click()
  await page.waitForTimeout(2500)

  const title = await page.locator('h1').first().textContent().catch(() => null)
  const attentionTitle = await page.locator('.dsh-portfolio-attention-title').textContent().catch(() => null)
  const attentionNote = await page.locator('.dsh-portfolio-attention-note').textContent().catch(() => null)
  const attentionError = await page.locator('.dsh-portfolio-attention-error').textContent().catch(() => null)
  const stats = await page.locator('.dsh-portfolio-stat-value').allTextContents().catch(() => [])
  const tabs = await page.locator('[role="tab"]').allTextContents().catch(() => [])
  console.log('TITLE', JSON.stringify(title))
  console.log('ATTENTION_TITLE', JSON.stringify(attentionTitle))
  console.log('ATTENTION_NOTE', JSON.stringify(attentionNote))
  console.log('ATTENTION_ERROR', JSON.stringify(attentionError))
  console.log('STATS', JSON.stringify(stats))
  console.log('TABS', JSON.stringify(tabs))

  // Existing tabs must still switch without errors.
  const tabButtons = page.locator('[role="tab"]')
  const tabCount = await tabButtons.count()
  for (let index = tabCount - 1; index >= 0; index -= 1) {
    await tabButtons.nth(index).click()
    await page.waitForTimeout(250)
  }
  console.log('TABPANEL', await page.locator('[role="tabpanel"]').count())

  await page.screenshot({ path: '/tmp/portfolio-m3-desktop.png', fullPage: true })

  // Mobile + dark.
  await page.setViewportSize({ width: 390, height: 844 })
  await page.emulateMedia({ colorScheme: 'dark' })
  await page.waitForTimeout(600)
  const overflow = await page.evaluate(() => ({
    scrollWidth: document.documentElement.scrollWidth,
    clientWidth: document.documentElement.clientWidth,
  }))
  console.log('MOBILE', JSON.stringify(overflow))
  await page.screenshot({ path: '/tmp/portfolio-m3-mobile-dark.png', fullPage: true })

  console.log('ERRORS', JSON.stringify(errors))
  await browser.close()
}

main().catch(error => {
  console.error('SMOKE_FAILED', error)
  process.exitCode = 1
})
