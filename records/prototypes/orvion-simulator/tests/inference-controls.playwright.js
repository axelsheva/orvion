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
  const status = async () => (await read()).inference
  const shot = async (p, name) => {
    await p.evaluate(async () => {
      await document.fonts.ready
      window.scrollTo(0, 0)
    })
    await p.screenshot({
      path: 'inference-control-' + name + '.png',
      animations: 'disabled',
      fullPage: !(await p.getByRole('dialog').count()),
    })
  }
  const record = (p, name) =>
    p.screenshot({ path: 'review-' + name + '.png', fullPage: true, animations: 'disabled' })
  const link = (p, name) => p.getByRole('link', { name, exact: true }).click()
  const main = page.locator('main')
  const endpoint = '**/api/network/panel'
  const before = (await read()).net.customers[0].available
  for (const p of [page, service, desk, operator]) await p.setViewportSize({ width: 1440, height: 960 })
  await desk.goto(base + '/desktop#/connection')
  await click(desk, 'Получить код')
  const code = await desk.getByLabel('Код связи').innerText()
  await page.goto(base + '/web#/inference/new')
  await click(page, 'Подключить Desktop')
  await page.getByLabel('Одноразовый код').fill(code)
  await click(page, 'Подключить')
  const waitForOrder = async (id) => {
    await page.bringToFront()
    await page.waitForURL('**/web#/inference/progress/' + id)
    await see(main, 'Выполнить 9 запросов')
  }
  const select = async (sample) => {
    await desk.bringToFront()
    await desk.getByLabel('Тестовый вход').selectOption(sample)
    await desk.getByLabel('Режим данных').selectOption('encrypted')
  }
  const test = () => click(desk, 'Провести пробу · 0 ORV')
  const request = async (sample) => {
    await click(main, 'Передать в Desktop')
    await see(page, 'Инференс ждёт подтверждения')
    await select(sample)
  }
  const checked = async (label) => {
    await desk.bringToFront()
    await desk.getByRole('checkbox', { name: /Я сверил/ }).check()
    await click(desk, label)
    await by(desk, label).waitFor({ state: 'hidden' })
    await page.bringToFront()
  }
  const launch = async (id, kind) => {
    await page.bringToFront()
    await page.goto(base + '/web#/inference/new')
    await request('brief')
    await test()
    await see(desk, 'Проба прошла · 0 ORV')
    await checked('Подтвердить резерв')
    await waitForOrder(id)
    await service.goto(base + '/#/inference/' + id)
    const scenario = service.getByLabel('Условие опыта')
    await scenario.waitFor()
    await scenario.selectOption(kind)
    const run = await status()
    if (run.orders.at(-1).fault !== kind)
      await service.waitForFunction(
        (k) =>
          document.querySelector('select[aria-label="Заказ инференса"]') &&
          Array.from(document.querySelectorAll('select')).some((el) => el.value === k && !el.disabled),
        kind,
      )
    await page.bringToFront()
  }
  const step = async (label) => {
    const button = by(main, label)
    await button.click()
    await button.waitFor({ state: 'hidden' })
  }
  const complete = async () => {
    await step('Выполнить 9 запросов')
    await step('Сдать ответ №10')
    await step('Подтвердить доступность')
    await step('Повторить на другом узле')
  }
  const pay = async () => {
    await step('Завершить срок возражения')
    await step('Провести выплату')
  }
  const close = async (disputed = false) => {
    await click(main, 'Закрыть заказ')
    await click(page.getByRole('dialog'), 'Передать в Desktop')
    if (disputed) {
      await text(desk, 'После решения арбитров вернётся 1,63 ORV')
      await text(desk, 'Если срок истечёт без решения, вернётся 1,72 ORV')
      await record(desk, 'refund-options')
    }
    const overview = watch(await page.context().newPage())
    await overview.goto(base + '/web#/workspace')
    await link(overview.locator('main'), 'К запросу')
    await overview.waitForURL('**/web#/inference/billing/*')
    await overview.close()
    await checked('Подтвердить закрытие')
    await page.getByText('Инференс ждёт подтверждения', { exact: true }).waitFor({ state: 'hidden' })
  }
  // A trial in a second Desktop tab replaces a local pre-trial choice.
  await request('brief')
  await desk.getByRole('checkbox', { name: /Пропустить пробу/ }).check()
  const confirm = desk.getByRole('checkbox', { name: /Я сверил/ })
  await confirm.check()
  check(await by(desk, 'Подтвердить резерв').isEnabled(), 'Initial confirmation')
  const peer = watch(await page.context().newPage())
  await peer.goto(base + '/desktop#/connection')
  await peer.getByLabel('Тестовый вход').selectOption('report')
  await peer.getByLabel('Режим данных').selectOption('public')
  await click(peer, 'Провести пробу · 0 ORV')
  await see(peer, 'Проба прошла · 0 ORV')
  await desk.bringToFront()
  await see(desk, 'Проба прошла · 0 ORV')
  check((await desk.getByLabel('Режим данных').inputValue()) === 'public', 'Mode after trial')
  check((await desk.getByLabel('Тестовый вход').inputValue()) === 'report', 'Input after trial')
  check(!(await confirm.isChecked()), 'Old Desktop consent reused for a different input and mode')
  check(await by(desk, 'Подтвердить резерв').isDisabled(), 'Requires a fresh acknowledgement')
  await record(desk, 'changed-trial')
  await peer.close()
  await click(desk, 'Отклонить')
  await page.bringToFront()
  await see(page, 'Передать в Desktop')
  check((await read()).net.customers[0].available === before, 'Changed input spent funds')
  // A failed trial cannot be retargeted, skipped, or approved.
  await request('broken')
  await test()
  await see(desk, 'Проба не прошла · 0 ORV')
  check(await by(desk, 'Подтвердить резерв').isDisabled(), 'Failed trial was signable')
  check(await desk.getByLabel('Тестовый вход').isDisabled(), 'Failed input is editable')
  check(!(await desk.getByRole('checkbox', { name: /Пропустить пробу/ }).count()), 'Late skip')
  await shot(desk, 'failed')
  await click(desk, 'Отклонить')
  await page.bringToFront()
  await see(page, 'Передать в Desktop')
  check((await read()).net.customers[0].available === before, 'Trial spent funds')
  // Both lost responses must resolve to a single ticket in the initiating tab.
  const other = watch(await page.context().newPage())
  await other.goto(base + '/web#/inference/new')
  await other.getByLabel('Seed', { exact: true }).fill('71')
  await page.bringToFront()
  const drop = (type) => async (route) => {
    if (route.request().postDataJSON().action.type !== type) return route.continue()
    await route.fetch()
    return route.abort('failed')
  }
  const pending = drop('inferencePropose')
  await page.route(endpoint, pending)
  await click(main, 'Передать в Desktop')
  await see(page, 'Ответ потерян')
  await page.unroute(endpoint, pending)
  await click(page, 'Проверить исход')
  await see(page, 'Инференс ждёт подтверждения')
  // An explicit link can follow this submission. Render must never adopt it.
  const overview = watch(await page.context().newPage())
  await overview.goto(base + '/web#/workspace')
  await link(overview.locator('main'), 'К запросу')
  await see(overview, 'Черновик в Desktop')
  check(
    overview.url() === page.url() && overview.url().includes('inference/new?ticket='),
    'Wrong service for the draft',
  )
  await record(overview, 'draft')
  await overview.reload()
  await see(overview, 'Черновик в Desktop')
  const render = watch(await page.context().newPage())
  await render.goto(base + '/web#/workspace/new')
  await see(render, 'В Desktop уже есть другой запрос')
  check(!render.url().includes('ticket='), 'Render adopted the inference ticket')
  // Lose status as well as the write reply. The initiating tab should recover the same order.
  await page.route(endpoint, (route) => route.abort('failed'))
  await page.bringToFront()
  await see(page, 'Нет связи с Simulator')
  await other.bringToFront()
  await see(other, 'Инференс ждёт подтверждения')
  check(await by(other, 'Ждём решения в Desktop').isDisabled(), 'Competing submit')
  await select('broken')
  const risk = desk.getByRole('checkbox', { name: /Пропустить пробу/ })
  await risk.check()
  await desk.getByLabel('Режим данных').selectOption('public')
  check(!(await risk.isChecked()), 'Retained consent for another mode')
  await risk.check()
  await shot(desk, 'skip')
  const decision = drop('decide')
  await desk.route(endpoint, decision)
  await checked('Подтвердить резерв')
  await desk.bringToFront()
  await text(desk, 'Ответ потерян')
  await desk.unroute(endpoint, decision)
  await click(desk, 'Проверить исход')
  await overview.bringToFront()
  await overview.waitForURL('**/web#/inference/progress/1')
  await overview.close()
  await render.bringToFront()
  await render.getByText('В Desktop уже есть другой запрос').waitFor({ state: 'hidden' })
  check(!(await render.getByText('Новый резерв не создан.').count()), 'Render denied an existing reserve')
  await render.close()
  await page.unroute(endpoint)
  await page.bringToFront()
  await waitForOrder(1)
  await record(page, 'restored')
  await other.bringToFront()
  await see(other, 'Передать в Desktop')
  check(
    other.url().endsWith('/inference/new') &&
      (await other.getByLabel('Seed', { exact: true }).inputValue()) === '71',
    'Foreign redirect or draft replaced',
  )
  await other.close()
  check(
    (await status()).orders.length === 1 && (await read()).net.customers[0].available === before - 10000000,
    'Duplicate hold',
  )
  await page.bringToFront()
  await complete()
  await link(main, 'Сверка')
  await see(page, 'Два журнала подтвердили ошибку входа')
  check(!(await by(page, 'Получить ответ №10').count()), 'Invalid input yielded content')
  await shot(page, 'invalid')
  await pay()
  const invalid = (await status()).orders[0]
  check(
    invalid.paid === 10 && invalid.useful === 0 && invalid.totals.work === 8000000,
    'Input failure unpaid',
  )
  await launch(2, 'foreign')
  await text(page, 'Другой профиль GPU')
  await complete()
  await see(main, 'Повторить на профиле A')
  await link(main, 'Сверка')
  await see(main, 'Профиль B отклонён')
  await shot(page, 'foreign')
  const foreign = (await status()).orders[1]
  check(!foreign.last.comparison && !foreign.last.costs.checks && !foreign.frozen, 'Foreign profile charged')
  await step('Повторить на профиле A')
  await see(page, 'Совпали все токены')
  await pay()
  check((await status()).orders[1].totals.returned === 900000, 'Foreign retry changed bill')
  await launch(3, 'smaller')
  await text(page, 'Подмена модели')
  await complete()
  await link(main, 'Сверить ответ №10')
  await see(page, 'Первое различие №119')
  await click(page, '№221')
  check((await main.getByLabel('Позиция токена').inputValue()) === '221', 'Second change')
  await click(page, '№411')
  await shot(page, 'smaller')
  await page.selectOption('select[aria-label="Выберите запрос"]', '1')
  await see(main, 'Совпали все токены')
  await page.selectOption('select[aria-label="Выберите запрос"]', '10')
  await see(main, 'Первое различие №119')
  await link(main, 'К расчёту и спорам')
  await close(true)
  await text(page, 'Заказ закроется после решения')
  await service.bringToFront()
  await click(service, 'До конца срока без решения')
  await service.getByRole('dialog').getByText('Завершить срок спора?').waitFor()
  await service.keyboard.press('Escape')
  await click(service, 'До конца срока без решения')
  await click(service, 'Завершить без решения')
  await page.bringToFront()
  await see(page, 'Срок истёк')
  await shot(page, 'timeout')
  const expired = (await status()).orders[2]
  check(
    expired.paid === 9 && expired.totals.returned === 1720000 && !expired.totals.disputes,
    'Timeout paid twice',
  )
  await launch(4, 'short')
  await text(page, 'Ответ короче на один токен')
  await complete()
  await link(main, 'Сверить ответ №10')
  await text(page, 'Длины различаются')
  await see(main, 'нет')
  await shot(page, 'short')
  await step('Получить решение')
  await link(main, 'К расчёту и спорам')
  await close()
  await text(main, 'Заказ закрыт')
  check((await status()).orders[3].totals.returned === 1630000, 'Dispute closure')
  await launch(5, 'clean')
  await text(page, 'Полное совпадение')
  await complete()
  await pay()
  check((await status()).orders[4].useful === 10, 'Clean responses')
  const wallet = watch(await page.context().newPage())
  const picker = wallet.getByLabel('Заказ инференса')
  await wallet.goto(base + '/desktop#/wallet/inference/404')
  await see(wallet, 'Заказ не найден в текущем запуске.')
  check((await picker.inputValue()) === '', 'Unknown wallet link opened another order')
  await record(wallet, 'unknown-order')
  await picker.selectOption('2')
  await wallet.waitForURL('**/desktop#/wallet/inference/2?run=1')
  await wallet.reload()
  await see(wallet, 'Журнал инференса')
  check((await picker.inputValue()) === '2', 'Wallet lost selected order on reload')
  await picker.selectOption('3')
  await wallet.waitForURL('**/desktop#/wallet/inference/3?run=1')
  await wallet.goBack()
  await wallet.waitForFunction(() => document.querySelector('[aria-label="Заказ инференса"]')?.value === '2')
  await wallet.goForward()
  await wallet.waitForFunction(() => document.querySelector('[aria-label="Заказ инференса"]')?.value === '3')
  await wallet.goto(base + '/desktop#/wallet/inference/1?run=99')
  await see(wallet, 'Заказ не найден в текущем запуске.')
  await wallet.close()
  await operator.goto(base + '/operator#/inference/5')
  await text(operator, 'Доходы по заказу')
  check(!(await by(operator, 'Проверить 1 000 запросов').count()), 'Operator controls')
  await service.bringToFront()
  await click(service, 'Проверить 1 000 запросов')
  await see(service, 'Допущен')
  await shot(service, 'series-clean')
  const series = (await status()).series
  check(series.requests === 1000 && !series.differences && !series.closed, 'Clean repeat drift')
  await click(service, 'Внести одно расхождение')
  await click(service, 'Проверить с расхождением')
  await see(service, 'Закрыт')
  await shot(service, 'series-closed')
  const closed = (await status()).series
  check(closed.closed && closed.differences === 1 && closed.first === 1000, 'Drift did not close')
  await page.bringToFront()
  await link(main, 'Все запуски')
  await see(main, 'Профиль A закрыт')
  check(!(await main.getByRole('link', { name: 'Новый запуск' }).count()), 'Closed profile offered an order')
  await page.goto(base + '/web#/inference/compare/999')
  await see(main, 'Запуск или попытка недоступны')
  await page.goto(base + '/web#/inference/compare/3?unit=10&attempt=1')
  await see(main, 'Первое различие №119')
  await page.route(endpoint, (route) => route.abort('failed'))
  await see(main, 'Нет связи с Simulator')
  const html = await page.locator('body').innerText()
  check(!/I003|Lyra 7B|Atlas 11|Polar 07/.test(html), 'Private data offline')
  await shot(page, 'offline')
  await page.unroute(endpoint)
  await click(page, 'Повторить')
  await see(main, 'Первое различие №119')
  await desk.bringToFront()
  await click(desk, 'Отозвать доступ')
  await click(desk.getByRole('dialog'), 'Отозвать')
  await page.bringToFront()
  await see(main, 'Подключить Desktop')
  check(!/I003|Atlas 11|Polar 07/.test(await main.innerText()), 'Private data after disconnect')
  check(!errors.length, errors.join(' · '))
  return 'INFERENCE_CONTROLS_OK'
}
