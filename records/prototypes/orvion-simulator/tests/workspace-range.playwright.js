async (page) => {
  // The main journey leaves Web disconnected. Use an independent range with a nonzero offset.
  const base = new URL(page.url()).origin
  const errors = []
  page.setDefaultTimeout(6500)
  page.on('pageerror', (e) => errors.push(e.message))
  await page.goto(base + '/web')
  await page.getByText('Обзор сети', { exact: true }).first().waitFor()
  const other = await page.context().newPage()
  await other.goto(base + '/web')
  let stamp = {}
  const panel = async (role, action) => {
    const v = await other.evaluate(
      async (msg) => {
        const client = localStorage.getItem('orvion-web-client-v2')
        const r = await fetch('/api/network/panel', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ client, ...msg }),
        })
        if (!r.ok) throw Error(await r.text())
        return r.json()
      },
      { role, action: { ...stamp, ...action } },
    )
    if (v.linked) stamp = { workspace: v.workspace, run: v.run, serial: v.serial }
    return v
  }
  const { code } = await panel('desktop', { type: 'issue' })
  await panel('web', { type: 'pair', code })
  await page.bringToFront()
  await page.getByRole('link', { name: 'Новый заказ', exact: true }).click()
  const button = (name) => page.locator('main').getByRole('button', { name, exact: true })
  for (const step of ['К параметрам', 'К пробам', 'Запустить две пробы', 'Рассчитать', 'К условиям'])
    await button(step).click()
  await page.locator('main').getByRole('checkbox').check()
  // The other tab now owns the two latest trials. The first tab's offer must fail.
  const brief = {
    title: 'Дюны · кадры 30–50',
    scene: 'dunes',
    first: 30,
    count: 21,
    blender: '4.3',
    resolution: 1080,
    vram: 8,
    deadline: 3600,
    budget: 25000000,
    risk: 20000,
    outage: true,
  }
  const trial = []
  for (let i = 0; i < 2; i++) trial.push((await panel('web', { type: 'trial', brief })).trial)
  const { offers } = await panel('web', { type: 'estimate', brief })
  await button('Отправить в Desktop').click()
  await page.getByText('Два результата пробы', { exact: false }).waitFor()
  const rejectedUrl = page.url()
  const refused = new URLSearchParams(new URL(rejectedUrl).hash.split('?')[1]).get('ticket')
  await page.screenshot({ path: 'retest.png', animations: 'disabled' })
  await button('Вернуться к пробам').click()
  await button('Запустить две пробы').waitFor()
  if (!(await button('Рассчитать').isDisabled())) throw Error('stale scene trials still authorize a quote')
  await page.goto(rejectedUrl)
  const { pending } = await panel('web', { type: 'propose', intent: 'range-order', offer: offers[1], trial })
  if (!refused || refused === pending.ticket) throw Error('Two attempts have one ticket')
  await page.reload()
  await page.getByText('Проверьте журнал заказов', { exact: true }).waitFor()
  const confirmed = await panel('desktop', { type: 'decide', ticket: pending.ticket, accept: true })
  const job = confirmed.receipt.job
  await panel('web', { type: 'advance', job, stop: 'finish' })
  await other.close()
  await page.reload()
  await page.getByText('Проверьте журнал заказов', { exact: true }).waitFor()
  await page.goto(base + '/web#/workspace/new')
  await button('К параметрам').waitFor()
  await page.goto(base + '/web#/workspace/new?ticket=' + pending.ticket)
  await page.waitForURL((url) => url.hash === '#/workspace/job/' + job)
  const label = 'B' + (200 + job)
  const repeated = page.locator('button[aria-label^="Кадр 37,"][aria-label$="попыток 2"]')
  await repeated.locator('svg').waitFor()
  if ((await repeated.locator('small').innerText()) !== '✓') throw Error('Missing state on retry')
  await repeated.click()
  await page.getByAltText('Образец кадра 37').waitFor()
  for (const app of ['operator', '']) {
    await page.goto(base + '/' + app + '#/orders/' + job + '/8')
    const dialog = page.getByRole('dialog')
    await dialog.getByText('30–50', { exact: true }).first().waitFor()
    const selected = dialog.locator('.nl-frame[aria-pressed=true]')
    if ((await selected.innerText()) !== '37') throw Error('Relative frame number in ' + app)
    await dialog.getByRole('link', { name: 'Проверки кадра' }).click()
    await page
      .getByText(label + ' · Кадр 37', { exact: true })
      .first()
      .waitFor()
  }
  await page.goto(base + '/#/auction/' + job + '/8')
  const number = page.getByRole('spinbutton', { name: 'Кадр · 30–50' })
  if ((await number.inputValue()) !== '37') throw Error('Auction offset')
  await number.fill('40')
  await page.waitForURL((url) => url.hash === '#/auction/' + job + '/11')
  if ((await number.inputValue()) !== '40') throw Error('Lost range offset')
  if (errors.length) throw Error(errors.join(' | '))
  return 'RENDER_RANGE_UI_OK'
}
