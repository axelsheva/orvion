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
  await page.goto(url + '#/market')
  await heading(page, 'Рынок вычислений')
  expect((await snapshot()).net.prices.length > 1, 'No price history')
  const first = await snapshot()
  const busy = first.net.nodes.find((n) => n.active?.frame > 1)
  await page.goto(url + '#/nodes/' + busy.id)
  await click(dialog(page), 'B' + (busy.active.job + 200) + ' · Кадр ' + busy.active.frame)
  await wait(dialog(page), '.nl-frame[aria-pressed="true"]', String(busy.active.frame))
  expect(
    (await dialog(page).locator('.nl-frame[aria-pressed="true"]').innerText()) === String(busy.active.frame),
    'Wrong leased frame',
  )
  await click(dialog(page), 'Закрыть окно')
  await link(page, 'Рынок')
  await click(page, 'Спрос')
  await wait(page, '.mx-history', 'Кадров')
  await click(page, 'Цена')
  await page.getByRole('slider', { name: 'Время на графике' }).press('Home')
  await wait(page, '.mx-key', '00:00:00')
  await page.getByLabel('Класс видеопамяти').selectOption('16')
  await click(page, 'Свободны')
  const choose = first.net.nodes.filter(
    (n) =>
      n.kind === 'compute' && n.vram === 16 && n.online && !n.active && !n.reviewing && !n.history.restricted,
  )
  expect(
    choose.length > 0 && (await page.locator('.mx-offer button.nl-entity').count()) === choose.length,
    'Free 16 GB offers',
  )
  await link(page, 'Аукционы')
  await heading(page, 'Аукционы')
  const expected = first.net.nodes.find((n) => n.id === 16)
  await wait(page, '.mx-winner', expected.name)
  await page.locator('.mx-policy button').filter({ hasText: 'Очередь' }).click()
  await wait(page, '.mx-winning', 'Atlas 01')
  await wait(page, '.mx-winner', expected.name)
  await click(page, 'Отклонены')
  await wait(page, '.mx-code', 'PRICE')
  await click(page, 'Все')
  await page.locator('button.mx-bid').first().click()
  await wait(page, '.mx-expanded', 'Оценка')
  await click(page, 'Кадр в заказе')
  await dialog(page).locator('.nl-frame[aria-pressed="true"]').waitFor()
  await click(dialog(page), 'Закрыть окно')
  await link(page.locator('.mx-award'), 'Репутация')
  await heading(page, 'Репутация нод')
  await wait(page, '.mx-title', expected.name)
  await page.getByLabel('Группа исполнителей').selectOption('new')
  expect((await page.locator('button.mx-rep').count()) === 5, 'Wrong novice cohort')
  await link(page, 'Проверки')
  await heading(page, 'Проверки и споры')
  await click(page, 'Открытые споры')
  await wait(page, '.mx-case', 'Решение спора')
  expect((await page.locator('.mx-panel .nl-pair').count()) === 3, 'Independent panel')
  await click(page, 'Имитировать тайм-аут')
  await click(dialog(page), 'Имитировать тайм-аут')
  await wait(page, '.mx-case', 'Нет решения')
  expect(
    (await snapshot()).recent.some((e) => e.kind === 'timeout'),
    'Missing timeout trace',
  )
  await link(page, 'Лаборатория')
  await heading(page, 'Лаборатория экономики')
  const studies = () => page.evaluate(async () => await (await fetch('/api/network/studies')).json())
  const preset = page.getByLabel('Сценарий опыта')
  expect((await preset.locator('option').count()) === 11, 'Ten presets plus the load case')
  await preset.selectOption('power')
  await click(page, 'Сравнить стратегии')
  await wait(page, '.mx-result-name', 'Опыт №1')
  const edited = () => page.getByText(/Условия изменились/).isVisible()
  expect(!(await edited()), 'A saved preset must immediately match its result')
  await click(page, 'Оператор')
  await wait(page, '.mx-metrics', 'Затраты на энергию')
  await click(page, 'Создать ветку')
  await click(dialog(page), 'Отмена')
  expect(!(await page.getByText(/Ветка №1/).isVisible()), 'Cancelling must discard the branch draft')
  await click(page, 'Создать ветку')
  await fill(dialog(page), 'Тариф во второй половине', 100)
  await click(dialog(page), 'Применить параметры')
  expect(await edited(), 'Changed inputs must be visible before submission')
  await click(page, 'Сравнить стратегии')
  await wait(page, '.mx-result-name', 'Опыт №2')
  expect(!(await edited()), 'Branch inputs must match the new result')
  const [branch, source] = await studies()
  expect(
    branch.parent === source.id && source.rows.every((r, i) => r.powerCost > branch.rows[i].powerCost),
    'Tariff effect',
  )
  await click(page, 'Повторить')
  await wait(page, '.mx-result-name', 'Опыт №3')
  const [repeat] = await studies()
  expect(JSON.stringify(repeat.rows) === JSON.stringify(branch.rows), 'Results changed on replay')
  await click(page, 'По времени')
  await wait(page, '.mx-key', 'По ставке')
  await click(page, 'Баланс')
  await wait(page, '.mx-metrics', 'Расхождение')
  await download('JSON', 'study.json')
  await download('CSV', 'study.csv')
  expect((await snapshot()).run === first.run, 'Comparison replaced live state')

  // Start a separate market with no initial orders. All four applications share the next edit.
  await link(page, 'Сценарии')
  await click(page, 'Штатная работа')
  await fill(page, 'Вычислительные ноды', 3)
  await fill(page, 'Нод каждой другой роли', 0)
  await fill(page, 'Заказчики', 1)
  await page.locator('.nl-settings').getByLabel('Заказы', { exact: true }).fill('0')
  await page.getByLabel('Рыночный отбор', { exact: false }).check()
  await fill(page, 'Новички', 0)
  await fill(page, 'Нестабильная связь', 0)
  await fill(page, 'Неверные результаты', 0)
  await click(page, 'Создать запуск')
  await heading(page, 'Обзор сети')
  const operator = await tab('operator#/market')
  const web = await tab('web#/market')
  const desktop = await tab('desktop')
  const changeRate = async (rate) => {
    await click(operator, 'Изменить ставку · Atlas 01')
    await fill(dialog(operator), 'Ставка за кадр', rate)
    await click(dialog(operator), 'Сохранить изменения')
    await wait(web, '.mx-offer', String(rate).replace('.', ','))
  }
  await changeRate(0.061)
  await click(web, 'Создать заказ')
  await fill(dialog(web), 'Название проекта', 'Северный свет')
  await fill(dialog(web), 'Количество кадров', 1)
  await fill(dialog(web), 'Повторная проверка', 100)
  await dialog(web).getByLabel('Стратегия отбора').selectOption('price')
  await wait(web, 'dialog', 'Первый кадр · Atlas 01')
  await click(dialog(web), 'Отправить в Desktop')
  await wait(web, 'dialog', 'Запрос отправлен')
  await click(desktop, 'Заказ B201 · Северный свет')
  await wait(desktop, 'dialog', 'Решение одного спора')
  await wait(desktop, 'dialog', '0,208 ORV')
  expect(await button(dialog(desktop), 'Подтвердить резерв').isDisabled(), 'No consent')
  await dialog(desktop).getByRole('checkbox').check()
  await click(dialog(desktop), 'Подтвердить резерв')
  await wait(web, 'dialog', 'В работе')
  await click(dialog(web), 'Закрыть')
  await changeRate(0.19)
  await link(page, 'Аукционы')
  await wait(page, '.mx-winner', '0,061 ORV')
  for (let i = 1; i <= 6; i++) {
    await click(page, 'На шаг вперёд')
    await wait(page, '.nl-clock', '00:00:0' + i)
  }
  await link(operator, 'Ноды')
  await wait(operator, '.nl-node-row', 'Проверка')
  await link(web, 'Проверки')
  await click(web, 'Открыть спор')
  await click(dialog(web), 'Открыть спор')
  await link(page, 'Проверки')
  await wait(page, '.mx-panel', 'Возражение заказчика')
  await click(page, 'Принять кадр')
  await click(dialog(page), 'Принять кадр')
  await wait(web, '.mx-case', 'Принят')
  const end = await snapshot()
  const b = end.summary.balance
  expect(
    b.paid === 61000 &&
      b.charges === 8000 &&
      b.reserved === 0 &&
      b.returned === 139000 &&
      end.summary.balanced,
    'Settlement mismatch',
  )
  await link(operator, 'Начисления')
  await wait(operator, '.nl-kpi', '0,061')
  await wait(operator, '.sr-card', 'Баланс сходится')
  await link(web, 'Расчёт')
  await wait(web, '.sr-card', 'Баланс сходится')
  await wait(desktop, '.sr-card', '0,008 ORV')
  await link(desktop, 'Операции')
  await wait(desktop, '.nl-event', 'Плата за решение спора')
  // One hundred frames share the same reserve. Three refusals block Atlas but cannot revoke its first payment.
  await link(operator, 'Рынок')
  await click(operator, 'Изменить ставку · Atlas 01')
  await fill(dialog(operator), 'Ставка за кадр', 0.07)
  await dialog(operator).getByLabel('Поведение').selectOption('invalid')
  await click(dialog(operator), 'Сохранить изменения')
  await link(web, 'Рынок')
  await wait(web, '.mx-offer', '0,07')
  await click(web, 'Создать заказ')
  await wait(web, 'dialog', 'На первую попытку каждого кадра')
  await wait(web, 'dialog', 'Повторные проверки и споры')
  await fill(dialog(web), 'Название проекта', 'Метеоры')
  await fill(dialog(web), 'Повторная проверка', 100)
  await dialog(web).getByLabel('Стратегия отбора').selectOption('price')
  await wait(web, 'dialog', 'Первый кадр · Atlas 01')
  await click(dialog(web), 'Отправить в Desktop')
  await link(desktop, 'Кошелёк')
  await click(desktop, 'Заказ B202 · Метеоры')
  await wait(desktop, 'dialog', 'Одна проверка')
  await wait(desktop, 'dialog', '0,002 ORV')
  await wait(desktop, 'dialog', 'Повторные проверки и споры')
  expect(
    !(await dialog(desktop).innerText()).includes('Проверки · до'),
    'Retry costs are not capped by the original estimate',
  )
  await dialog(desktop).getByRole('checkbox').check()
  await click(dialog(desktop), 'Подтвердить резерв')
  await wait(web, 'dialog', 'В работе')
  await click(dialog(web), 'Закрыть')
  await link(page, 'Обзор сети')
  await click(page, '×100')
  await click(page, 'Запустить')
  await wait(page, '.sr-heading', 'Завершён')
  const allFrames = await snapshot()
  const project = allFrames.net.orders[1]
  expect(
    project.paid === 100 &&
      project.reserved === 0 &&
      project.costs.checks === 206000 &&
      project.costs.panels === 15000 &&
      project.costs.fees === 100000,
    '100 frames, 3 replacements, 103 checks and 3 disputes',
  )
  expect(
    project.returned + project.spent + 321000 === 20800000 && allFrames.net.nodes[0].earned === 61000,
    'Invalid work must receive no credit',
  )
  expect(allFrames.net.nodes[0].history.restricted, 'Three refusals must block Atlas')
  await link(operator, 'Ноды')
  await wait(operator, '.nl-node-row', 'Ограничена')
  await link(operator, 'Репутация')
  await click(operator, 'Подать апелляцию')
  await click(dialog(operator), 'Подать апелляцию')
  await wait(operator, '.mx-detail-card', 'На рассмотрении')
  await link(page, 'Репутация')
  await click(page, 'Снять ограничение')
  await click(dialog(page), 'Снять ограничение')
  await wait(operator, '.mx-detail-card', 'Принята')
  const after = await snapshot()
  expect(
    !after.net.nodes[0].history.restricted && after.net.nodes[0].history.appeal === 'accepted',
    'The operator must see the new status',
  )
  expect(
    JSON.stringify(after.summary.balance) === JSON.stringify(allFrames.summary.balance),
    'An appeal cannot change settled payments',
  )
  await link(web, 'Заказы')
  await wait(web, '.nl-order-row', 'Метеоры')
  await link(page, 'Результаты')
  await wait(page, '.nl-compare', 'Расхождение')
  await page.getByRole('combobox', { name: 'Основной запуск' }).selectOption(String(first.run))
  await link(page, 'Аукционы запуска №' + first.run)
  await wait(page, '.mx-winner', expected.name)
  await wait(page, '.sr-heading', 'Архив')
  for (const p of [web, operator, desktop]) await p.close()
  // No assignment is a normal outcome at this price, including after the deadline.
  await link(page, 'Сценарии')
  await click(page, 'Низкая цена')
  await click(page, 'Создать запуск')
  await heading(page, 'Обзор сети')
  await link(page, 'Рынок')
  await page.locator('.mx-alert a').click()
  await wait(page, '.mx-code', 'PRICE')
  await click(page, '×100')
  await click(page, 'Запустить')
  await wait(page, '.mx-award', 'Кадр без назначения')
  await wait(page, '.mx-code', 'PRICE')
  await page.reload()
  await wait(page, '.mx-award', 'Кадр без назначения')
  expect((await snapshot()).summary.balance.reserved === 0, 'A never leased frame must be refunded')
  expect(errors.length === 0, errors.join('\n'))
  return 'MARKET_UI_OK'
}
