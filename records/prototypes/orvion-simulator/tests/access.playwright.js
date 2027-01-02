async (page) => {
  const url = new URL(page.url()).origin + '/'
  const expect = (ok, msg) => {
    if (!ok) throw new Error(msg)
  }
  const errors = []
  const observe = (p) => {
    p.setDefaultTimeout(9000)
    p.on('pageerror', (e) => errors.push(e.message))
    p.on('console', (m) => {
      if (m.type() === 'error') errors.push(m.text())
    })
  }
  observe(page)
  const button = (p, name) => p.getByRole('button', { name, exact: true })
  const click = (p, name) => button(p, name).click()
  const link = (p, name) => p.getByRole('link', { name, exact: true }).first().click()
  const heading = (p, name) => p.getByRole('heading', { level: 1, name, exact: true }).waitFor()
  const snapshot = () => page.evaluate(async () => await (await fetch('/api/network/state')).json())
  const dialog = (p) => p.getByRole('dialog').last()
  const wait = (p, where, word) => p.locator(where).filter({ hasText: word }).first().waitFor()
  const fill = (p, label, v) => p.getByLabel(label, { exact: false }).first().fill(String(v))
  const download = async (label, file) => {
    const pending = page.waitForEvent('download')
    await click(page, label)
    const item = await pending
    expect(!(await item.failure()), file)
    await item.saveAs(file)
  }
  const tab = async (path) => {
    const p = await page.context().newPage()
    observe(p)
    await p.goto(url + path)
    await p.locator('[data-run]').waitFor()
    return p
  }
  await page.setViewportSize({ width: 1360, height: 900 })
  const get = (path) => page.evaluate(async (key) => (await fetch('/api/network/' + key)).json(), path)
  const open = (path) => page.goto(url + '#/' + path)
  const selected = (p) => p.getByLabel('Нода для разбора')
  const start = async (example) => {
    await open('first')
    await click(page, 'Новый опыт')
    if (!example)
      await dialog(page)
        .getByRole('button', { name: /Пройти по шагам/ })
        .click()
    await click(dialog(page), example ? 'Открыть пример' : 'Подготовить сеть')
    await wait(page, '.fa-next', example ? 'Нода осталась без работы' : 'Подключите ноду')
  }
  const desktop = await tab('desktop#/first/1')
  await selected(desktop).waitFor()
  expect((await selected(desktop).inputValue()) === '1', 'Explicit node link')
  // The server accepts GPU 31. Deliver the reply only after the next run arrived over SSE.
  await open('first')
  let release
  const held = new Promise((resolve) => {
    release = resolve
  })
  await desktop.route(
    '**/api/network/commands',
    async (route) => {
      const response = await route.fetch()
      await held
      await route.fulfill({ response })
    },
    { times: 1 },
  )
  await click(desktop, 'Подключить GPU')
  await click(dialog(desktop), 'Добавить ноду')
  await wait(page, '.fa-next', 'Включите приём заказов')
  await start(false)
  await wait(desktop, '.fa-next', 'Подключите ноду')
  release()
  await button(desktop, 'Подключить GPU').click({ trial: true })
  expect(
    desktop.url().endsWith('#/first') && !(await selected(desktop).count()),
    'A node number from an unrelated run selected another GPU',
  )
  await click(desktop, 'Подключить GPU')
  await wait(desktop, 'dialog', '0,00 ORV')
  await click(dialog(desktop), 'Добавить ноду')
  await wait(page, '.fa-next', 'Включите приём заказов')
  const operator = await tab('operator#/first/105')
  const web = await tab('web#/first/105')
  const clients = [page, desktop, operator, web]
  const before = (await snapshot()).net.nodes[104]
  expect(
    !before.enabled && !before.earned && before.name === 'Aurora 01',
    'New node must have no earnings or automatic consent',
  )
  for (const client of clients) {
    await heading(client, 'Первая работа')
    expect((await selected(client).inputValue()) === '105', 'Common node not selected')
  }
  await click(operator, 'Изменить ставку')
  await fill(dialog(operator), 'Ставка за кадр', 0.101)
  await click(dialog(operator), 'Сохранить изменения')
  await wait(web, '.fa-pick', '0,101')
  await click(operator, 'Принимать заказы')
  await wait(web, '.fa-next', 'Создайте заказ')
  await click(web, 'Новый заказ')
  expect((await dialog(web).getByLabel('Количество кадров').inputValue()) === '100', 'Order size')
  expect((await dialog(web).getByLabel('Стратегия отбора').inputValue()) === 'value', 'Experimental default')
  await wait(web, '.mx-quote', 'Доступно нод · 105')
  await click(dialog(web), 'Отправить в Desktop')
  await wait(web, 'dialog', 'Запрос отправлен')
  await click(dialog(web), 'Закрыть окно')
  const approve = async (label, count = 100) => {
    await click(desktop, 'Проверить запрос')
    await wait(desktop, 'dialog', label)
    const order = (await snapshot()).net.orders.at(-1)
    expect(
      order.state === 'approval' && !order.reserved && order.count === count,
      'Reserve before confirmation',
    )
    expect(await button(dialog(desktop), 'Подтвердить резерв').isDisabled(), 'Checkbox required')
    await dialog(desktop).getByRole('checkbox').check()
    await click(dialog(desktop), 'Подтвердить резерв')
    await wait(page, '.fa-next', 'Продолжите расчёт')
    await click(page, '×100')
    await click(page, 'Запустить часы')
  }
  await approve('Ожидаемая цена')
  await wait(page, '.fa-next', 'Нода осталась без работы')
  await wait(page, '.fa-decision', 'Риск повтора')
  const base = await snapshot()
  const lost = base.net.nodes[104].access
  expect(
    lost.eligible === 100 && lost.lost === 100 && !lost.firstPaid && !lost.leases,
    'Access does not imply an award',
  )
  await page.locator('.fa-decision').getByRole('link', { name: 'Аукцион' }).click()
  await heading(page, 'Аукционы')
  await page.locator('.mx-winner').waitFor()
  await link(page, 'Доступ к рынку')
  await click(page, 'Новички')
  await fill(page, 'Нода, номер или GPU', 'Aurora')
  await page.locator('a.fa-member').filter({ hasText: 'Aurora 01' }).click()
  expect((await selected(page).inputValue()) === '105', 'Node link')
  await click(page, 'Изменить правило')
  expect(
    await page.locator('.fa-change-rule select').evaluate((e) => document.activeElement === e),
    'Rule picker is not focused',
  )
  await click(page, 'Создать ветку')
  await click(dialog(page), 'Создать ветку')
  await approve('Пробный доступ')
  for (const client of clients) {
    await wait(client, '.fa-next', 'Первая выплата')
    await wait(client, '.fa-timeline', '0,101')
    expect(
      (await client.locator('.fa-timeline li.done').count()) >= 5,
      'First payout not reflected in a client',
    )
  }
  await wait(page, '.fa-compare', '0,101')
  const end = await snapshot()
  const node = end.net.nodes[104]
  expect(
    end.summary.parent === base.run && end.summary.balanced && end.summary.balance.reserved === 0,
    'Branch balance',
  )
  expect(
    node.paid === 1 &&
      node.earned === 101000 &&
      node.access.firstCheck &&
      node.access.firstPaid.amount === 101000,
    'Checked payout',
  )
  const original = await get('report/' + base.run)
  expect(
    original.net.nodes[104].earned === 0 && original.net.orders[0].terms.strategy === 'value',
    'Source was changed',
  )
  await link(operator, 'Начисления')
  await wait(operator, '.sr-card', 'Баланс сходится')
  await link(web, 'Расчёт')
  await wait(web, '.sr-card', 'Баланс сходится')
  await link(desktop, 'Кошелёк')
  await heading(desktop, 'Кошелёк')
  await wait(desktop, '.sr-card', '0,101')
  await desktop.getByRole('button', { name: /Aurora 01.*0,101/ }).click()
  await wait(desktop, 'dialog', 'B201')
  await click(dialog(desktop), 'Закрыть окно')
  for (const p of [desktop, web, operator]) await link(p, 'Первая работа')
  await click(web, 'Создать заказ')
  await fill(dialog(web), 'Количество кадров', 2000)
  await dialog(web).getByLabel('Стратегия отбора').selectOption('entry')
  await wait(web, '.mx-quote', 'Первый кадр · Aurora 01')
  await click(dialog(web), 'Отправить в Desktop')
  await wait(web, 'dialog', 'Запрос отправлен')
  await click(dialog(web), 'Закрыть окно')
  await wait(page, '.fa-next', 'B202 · нужен резерв')
  expect(await page.locator('.fa-change-rule').filter({ hasText: 'B201' }).isVisible(), 'B202 hid B201')
  await approve('Пробный доступ', 2000)
  const tenthRow = '.fa-timeline li:last-child'
  for (const p of clients) {
    await wait(p, '.fa-next', 'Десятая выплата')
    await wait(p, tenthRow, 'B202')
  }
  const continued = await snapshot()
  const ten = continued.net.nodes[104].access.tenthPaid
  expect(ten.job === 2 && ten.amount === 101000 && continued.summary.balance.reserved === 0, 'Tenth payout')
  await page.locator(tenthRow + ' a').click()
  await wait(page, '.mx-winner', 'Aurora 01')
  expect(page.url().endsWith('/2/' + ten.frame + '/' + ten.attempt), 'Wrong tenth auction')
  for (const p of [desktop, web, operator]) await p.close()
  await start(true)
  await wait(page, '.fa-decision', '0,129')
  const initial = await snapshot()
  const history = () => get('research')
  const saved = page.getByLabel('Сохранённый опыт')
  let id = initial.researchId
  const run = async (label, view = 'abuse') => {
    await click(page, label)
    id++
    await page.waitForURL(url + '#/' + view + '/' + id)
    await saved.locator('option[value="' + id + '"]').waitFor({ state: 'attached' })
    expect((await saved.inputValue()) === String(id), 'New assessment was not selected')
  }
  await open('abuse/example')
  await wait(page, '.fa-verdict', '15 из 20')
  await run('Запустить опыт')
  await page.getByLabel(/Гипотеза · одна заявка/).check()
  await run('Запустить ветку')
  await wait(page, '.fa-verdict', '20 из 20')
  const [owners, originalProbe] = await history()
  expect(owners.parent === originalProbe.id && originalProbe.probe.reached === 15, 'Probe branch')
  await download('JSON', 'admission.json')
  await download('CSV', 'admission.csv')
  await saved.selectOption('example')
  await wait(page, '.fa-verdict', '15 из 20')
  const scenarios = page.locator('.fa-risk .fa-options button')
  expect((await scenarios.count()) === 8, 'Missing risk scenario')
  for (const i of [0, 2, 3, 4, 5, 6, 7]) {
    await scenarios.nth(i).click()
    await run('Запустить опыт')
    if (i < 4) await wait(page, '.fa-verdict', 'Критерий выполнен')
    else {
      await page.locator('.fa-bars').waitFor()
      expect((await page.locator('.fa-bars button').count()) === 5, 'Risk policies')
    }
    if (i === 3) {
      await click(page, 'Параметры')
      await fill(dialog(page), 'Сорвано чужих кадров', 11)
      await click(dialog(page), 'Применить параметры')
      await run('Запустить ветку')
      await wait(page, '.fa-verdict', 'Критерий не выполнен')
    }
  }
  const cases = (await history()).map((x) => x.research.probe?.case || x.research.policies.study.preset)
  expect(new Set(cases).size === 8, 'Missing recorded risk scenario')
  await open('trust/example')
  await heading(page, 'Лаборатория доверия')
  await fill(page, 'Условные успехи', 6)
  await click(page, 'История')
  await fill(page, 'Начальные оплаты', 2)
  await fill(page, 'GPU на одного оператора', 4)
  await click(page, 'Возврат')
  await fill(page, 'Восстановление после ограничения', 10)
  await fill(page, 'Первый seed', 4294967295)
  expect(await button(page, 'Сравнить пять правил').isDisabled(), 'Seed range must be valid')
  await fill(page, 'Первый seed', 48291)
  await fill(page, 'Число запусков', 2)
  await run('Сравнить пять правил', 'policies')
  const [test] = await history()
  expect(
    test.rows.length === 10 &&
      test.research.policies.trust.prior === 6 &&
      test.research.policies.trust.initialOk === 2 &&
      test.research.policies.trust.recovery === 10,
    'Trust edits',
  )
  for (const label of ['Заказчик', 'Оператор', 'Сеть', 'Рынок']) {
    await click(page, label)
    expect((await page.locator('.fa-matrix .fa-table-head button').count()) === 5, 'Matrix missing policies')
  }
  await page.getByLabel('Выбор seed').selectOption('48292')
  await page.getByLabel('Метрика пяти правил').selectOption('cost')
  await page.locator('.fa-bars button').first().click()
  await page.getByLabel('Выбор seed').selectOption('all')
  await download('JSON', 'access.json')
  await download('CSV', 'access.csv')
  const editor = await tab('#/trust')
  await fill(editor, 'Шаг приоритета', 7)
  await run('Повторить', 'policies')
  await editor
    .getByLabel('Сохранённый опыт')
    .locator('option[value="' + id + '"]')
    .waitFor({ state: 'attached' })
  expect(
    (await editor.getByLabel('Шаг приоритета', { exact: false }).inputValue()) === '7',
    'Another tab reset the open draft',
  )
  expect(
    (await editor.getByLabel('Сохранённый опыт').inputValue()) === String(test.id),
    'Another tab replaced the draft parent',
  )
  await editor.close()
  const [repeated] = await history()
  expect(
    repeated.parent === test.id && JSON.stringify(repeated.rows) === JSON.stringify(test.rows),
    'Repeat mismatch',
  )
  await link(page, 'Настроить ветку')
  await fill(page, 'Шаг приоритета', 5)
  await run('Запустить ветку', 'policies')
  const [branch, source] = await history()
  expect(
    branch.parent === source.id &&
      source.research.policies.trust.stride === 10 &&
      branch.research.policies.trust.stride === 5,
    'Changed baseline',
  )
  await saved.selectOption('example')
  await wait(page, '.fa-pick', 'Среднее по всем seed')
  expect((await page.getByLabel('Выбор seed').locator('option').count()) === 4, 'Example reset')
  await open('abuse/book')
  await wait(page, '.fa-results', 'Заявки с историей')
  await open('abuse/flood')
  await wait(page, '.fa-verdict', '10 × L')
  const final = await snapshot()
  expect(
    JSON.stringify(final.net) === JSON.stringify(initial.net) && initial.run === final.run,
    'Research altered the shared network',
  )
  expect(!errors.length, errors.join('\n'))
  return 'ACCESS_UI_OK'
}
