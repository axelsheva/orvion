async (page) => {
  const base = new URL(page.url()).origin
  const check = (ok, message) => {
    if (!ok) throw Error(message)
  }
  const errors = []
  const watch = (p) => {
    p.setDefaultTimeout(15000)
    p.on('pageerror', (e) => errors.push(e.message))
    return p
  }
  watch(page)
  const desk = watch(await page.context().newPage())
  const service = watch(await page.context().newPage())
  const operator = watch(await page.context().newPage())
  const by = (p, name) => p.getByRole('button', { name, exact: true })
  const click = (p, name) => by(p, name).click()
  const see = (p, name) => p.getByText(name, { exact: true }).first().waitFor()
  const text = (p, t) => p.getByText(t, { exact: false }).first().waitFor()
  const read = async () => (await page.request.get(base + '/api/network/state')).json()
  const status = async () => (await read()).storage
  const field = (p, label) => p.locator('dl>div').filter({ hasText: label }).first().locator('dd')
  const row = async (p, label, expected) => {
    await field(p, label).waitFor()
    check(
      (await field(p, label).innerText()).includes(expected),
      label + ' expected ' + expected + ' in ' + (await field(p, label).innerText()),
    )
  }
  const shot = async (p, name) => {
    await p.evaluate(async () => {
      await document.fonts.ready
      window.scrollTo(0, 0)
    })
    await p.screenshot({
      path: 'storage-control-' + name + '.png',
      animations: 'disabled',
      fullPage: !(await p.getByRole('dialog').count()),
    })
  }
  const requests = []
  desk.on('request', (req) => {
    if (req.url().endsWith('/panel') && req.method() === 'POST') requests.push(req.postData())
  })
  for (const p of [page, service, desk, operator]) await p.setViewportSize({ width: 1440, height: 960 })
  await desk.goto(base + '/desktop#/connection')
  await click(desk, 'Получить код')
  const code = await desk.getByLabel('Код связи').innerText()
  await page.goto(base + '/web#/storage/new')
  await click(page, 'Подключить Desktop')
  await page.getByLabel('Одноразовый код').fill(code)
  await click(page, 'Подключить')
  await see(page, '0,96 ORV')
  // Selecting the same preset twice must keep a usable quote.
  await click(page, '4 · Сбой')
  check((await page.locator('.sw-amount b').innerText()) === '0,96 ORV', 'repeat cleared quote')
  check(await by(page, 'Отправить в Desktop').isEnabled(), 'repeat blocked submission')
  const other = watch(await page.context().newPage())
  await other.goto(base + '/web#/storage/new')
  await click(other, '30 · Серия')
  await see(other, '7,20 ORV')
  await page.bringToFront()
  const before = (await read()).net.customers[0].available
  await click(page, '2 · Расчёт')
  await see(page, '0,48 ORV')
  let lost = false
  const endpoint = '**/api/network/panel'
  const drop = async (route) => {
    if (route.request().postDataJSON().action.type === 'storagePropose' && !lost) {
      lost = true
      await route.fetch()
      return route.abort('failed')
    }
    return route.continue()
  }
  await page.route(endpoint, drop)
  await click(page, 'Отправить в Desktop')
  await see(page, 'Ответ потерян')
  check(lost, 'no lost reply')
  await click(page, 'Проверить исход')
  await page.unroute(endpoint, drop)
  await see(page, 'Хранение ждёт подтверждения')
  check((await status()).totals.held === 0, 'amount held before confirmation')
  const approve = async () => {
    await desk.bringToFront()
    await desk.getByLabel('Тестовый файл').selectOption('halo')
    await desk.getByLabel('Режим данных').selectOption('public')
    await desk.getByRole('checkbox').first().check()
    check(await by(desk, 'Подтвердить резерв').isDisabled(), 'Public mode accepted')
    await desk.getByLabel('Режим данных').selectOption('encrypted')
    check(!(await desk.getByRole('checkbox').first().isChecked()), 'consent survived a mode change')
    await desk.getByRole('checkbox').first().check()
    await click(desk, 'Подтвердить резерв')
    await by(desk, 'Подтвердить резерв').waitFor({ state: 'hidden' })
    await page.bringToFront()
    await page.getByRole('heading', { name: 'Реплики и проверки', level: 1 }).waitFor()
  }
  await other.bringToFront()
  await see(other, 'Хранение ждёт подтверждения')
  await see(other, '7,20 ORV')
  check(await by(other, 'Отправить в Desktop').isDisabled(), 'competing request enabled')
  await approve()
  await other.bringToFront()
  await click(other, 'Пересчитать')
  await see(other, '7,20 ORV')
  check(other.url().endsWith('/storage/new'), 'foreign receipt replaced the draft')
  check((await by(other, '30 · Серия').getAttribute('aria-pressed')) === 'true', 'lost term')
  await other.close()
  await page.bringToFront()
  check(!requests.some((r) => /encrypted|public|folder|mode|\.rgba/.test(r)), 'Desktop local data on wire')
  check((await status()).totals.held === 480000 && (await status()).orders.length === 1, 'duplicate hold')
  await click(page, 'Осмотреть 30 частей')
  await click(page, 'Принять интервал 1')
  await service.goto(base + '/#/storage/1')
  await click(service, 'Удалить реплику 1')
  await see(service, 'Удалена')
  await page.bringToFront()
  await see(page, 'Удалена')
  await click(page, 'Осмотреть 30 частей')
  await see(page, 'Принять интервал 2')
  await operator.goto(base + '/operator#/storage/1')
  for (const p of [operator, service]) {
    await p.bringToFront()
    await text(p, '30 из 30 · интервал 2')
    await row(p, 'Последний расчёт', '0,12 ORV · интервал 1')
  }
  await click(service, 'Принять интервал 2')
  await service.getByRole('dialog').getByText('Завершить выдачу?').waitFor()
  await service.keyboard.press('Escape')
  check((await status()).orders[0].phase === 'checked', 'simulator closed on cancel')
  await page.bringToFront()
  await click(page, 'Принять интервал 2')
  const confirm = page.getByRole('dialog', { name: 'Закрыть выдачу без копии?' })
  await confirm.getByRole('link', { name: 'Сначала получить файл' }).waitFor()
  await shot(page, 'deadline')
  await page.setViewportSize({ width: 320, height: 844 })
  await shot(page, 'deadline-320')
  await page.keyboard.press('Escape')
  await page.setViewportSize({ width: 1440, height: 960 })
  check((await status()).orders[0].phase === 'checked', 'dismissal closed retrieval')
  await click(page, 'Принять интервал 2')
  await click(confirm, 'Закрыть без копии')
  await see(page, 'Выдача закончилась')
  const done = (await status()).orders[0]
  check(
    done.held === 0 && done.earnings.join() === '120000,240000' && done.returned === 120000,
    'wrong keeper payments',
  )
  check((await read()).net.customers[0].available === before - 360000, 'wallet did not reconcile')
  await page.goto(base + '/web#/storage/billing/1')
  await see(page, 'Итог заказа')
  await see(page, 'Выдача закрыта. Desktop не получил копию.')
  const table = page.getByRole('table', { name: 'Выплаты по интервалам' })
  await table.getByRole('columnheader', { name: 'Vega 12' }).waitFor()
  await table.getByRole('cell', { name: /Интервал 2.*Vega 12.*0,12 ORV/ }).waitFor()
  const sums = (await page.locator('.sw-total').innerText()).replace(/\s+/g, ' ')
  check(sums.includes('0,12 ORV 0,24 ORV 0,36 ORV'), 'Web sums ' + sums)
  await row(page, 'Вернулось', '0,12 ORV')
  await shot(page, 'web')
  await desk.goto(base + '/desktop#/wallet/storage/1')
  await see(desk, 'Журнал хранения')
  await row(desk, 'Nord 04', '0,12 ORV')
  await row(desk, 'Vega 12', '0,24 ORV')
  await row(desk, 'Возврат', '0,12 ORV')
  await shot(desk, 'desktop')
  await operator.goto(base + '/operator#/storage/1')
  for (const [p, role] of [
    [service, 'simulator'],
    [operator, 'operator'],
  ]) {
    await p.bringToFront()
    await see(p, 'Последний интервал принят')
    for (const [i, keeper, expected] of [
      [1, 'Nord 04', '0,12 ORV'],
      [2, 'Vega 12', '0,24 ORV'],
    ]) {
      const card = p
        .locator('section')
        .filter({ hasText: keeper + ' · Реплика ' + i })
        .last()
      await row(card, 'Доход по заказу', expected)
    }
    await row(p, 'Возврат', '0,12 ORV')
    await shot(p, role)
  }
  await page.bringToFront()
  await page.goto(base + '/web#/workspace/billing')
  await see(page, 'Общий кошелёк · Хранение')
  check(!(await page.locator('main').innerText()).includes('Расхождение'), 'Render reports a wallet mismatch')
  await page.goto(base + '/web#/storage/new')
  await click(page, 'Отправить в Desktop')
  await desk.goto(base + '/desktop#/connection')
  await approve()
  await service.goto(base + '/#/storage/2')
  await click(service, 'Потеря вне выборки')
  await see(service, 'Нет 26 частей')
  await page.bringToFront()
  await see(page, 'Нет 26 частей')
  await click(page, 'Осмотреть 30 частей')
  await see(page, 'Принять интервал 1')
  check((await status()).orders[1].inspection.correct[1] === 30, 'constructed miss did not pass sample')
  await click(page, 'Сверить реплику 2')
  await see(page, 'Ошибка · интервал 1')
  await shot(page, 'sample-miss')
  await page.goto(base + '/web#/storage')
  await page.locator('.sw-file-row').filter({ hasText: 'S001' }).click()
  await page.reload()
  await text(page, 'Заказ S001')
  await page.locator('aside').getByRole('link', { name: 'Реплики и проверки' }).click()
  check(page.url().endsWith('/replicas/1'), 'lost selected order')
  await page.goto(base + '/web#/storage/recovery/999')
  await see(page, 'Заказ хранения не найден')
  await page.goto(base + '/web#/storage/recovery/2')
  await text(page, 'Halo.rgba')
  const offline = (route) => route.abort('failed')
  await page.route(endpoint, offline)
  await see(page, 'Нет связи с Simulator')
  const html = await page.locator('body').innerText()
  check(!/Halo\.rgba|S002|Vega 12|Nord 04/.test(html), 'offline details leaked')
  await shot(page, 'offline')
  await page.unroute(endpoint, offline)
  await click(page, 'Повторить')
  await text(page, 'Halo.rgba')
  // A disputed cancellation has the same last chance to obtain a copy.
  await page.goto(base + '/web#/storage/billing/2')
  await click(page, 'Запросить отмену')
  await desk.bringToFront()
  await by(desk, 'Подтвердить отмену').waitFor()
  await desk.getByRole('checkbox').first().check()
  await click(desk, 'Подтвердить отмену')
  await page.bringToFront()
  await click(page, 'Открыть спор')
  await click(page, 'Собрать ответы')
  await confirm.getByRole('link', { name: 'Сначала получить файл' }).click()
  await see(page, 'Источник файла')
  check((await status()).orders[1].phase === 'disputed', 'recovery link closed the dispute')
  await page.goto(base + '/web#/storage/billing/2')
  await click(page, 'Собрать ответы')
  await click(confirm, 'Закрыть без копии')
  await see(page, 'Выдача закрыта. Desktop не получил копию.')
  const disputed = (await status()).orders[1]
  check(
    disputed.held === 0 && disputed.returned === 840000 && disputed.earnings.join() === '120000,0',
    'wrong dispute payout',
  )
  check(!errors.length, errors.join(' · '))
  return 'STORAGE_CONTROLS_OK'
}
