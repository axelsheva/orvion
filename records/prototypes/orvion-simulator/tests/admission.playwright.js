// Real UI events drive this path. Read the local API only to verify the result.
async (page) => {
  const url = new URL(page.url()).origin + '/'
  const errors = []
  const check = (ok, msg) => {
    if (!ok) throw Error(msg)
  }
  const observe = (p) => {
    p.setDefaultTimeout(10000)
    p.on('pageerror', (e) => errors.push(e.message))
    p.on('console', (m) => {
      if (m.type() === 'error') errors.push(m.text())
    })
  }
  observe(page)
  const button = (p, name) => p.getByRole('button', { name, exact: true })
  const click = (p, name) => button(p, name).click()
  const link = (p, name) => p.getByRole('link', { name, exact: true }).first().click()
  const by = (p, where, text) => p.locator(where).filter({ hasText: text }).first().waitFor()
  const dialog = (p) => p.getByRole('dialog').last()
  const get = (key) => page.evaluate(async (k) => (await fetch('/api/network/' + k)).json(), key)
  const state = () => get('state')
  const save = async (name, file) => {
    const pending = page.waitForEvent('download')
    await click(page, name)
    const item = await pending
    check(!(await item.failure()), file)
    await item.saveAs(file)
  }
  const tab = async (role) => {
    const p = await page.context().newPage()
    observe(p)
    await p.goto(url + role + '#/admission')
    await p.locator('.al-grid').waitFor()
    return p
  }
  const fit = async (p) => {
    const result = await p.evaluate(() => {
      const max = document.documentElement.scrollWidth
      const overlap = [
        ...document.querySelectorAll('main button,main a,dialog button,dialog input,dialog select'),
      ].filter((el) => el.offsetHeight && el.getBoundingClientRect().right > innerWidth + 1)
      return { width: innerWidth, max, bad: overlap.map((el) => el.outerHTML.slice(0, 90)) }
    })
    check(result.width >= result.max && !result.bad.length, 'Width ' + JSON.stringify(result))
  }
  await page.setViewportSize({ width: 1440, height: 960 })
  await page.goto(url + '#/admission')
  await by(page, '.nl-kpi', '15 / 20')
  check((await page.locator('.al-grid button').count()) === 100, 'Frame grid')
  await by(page, '.al-inspector', 'Срыв аренды')
  const key = await page.locator('.al-inspector strong').first().textContent()
  await link(page, 'Кто владелец')
  await by(page, '.al-graph button[aria-pressed=true]', key)
  await click(page, 'Показать в очереди')
  await by(page, '.al-inspector', key)
  await click(page, 'Повтор в раунде 2 · Atlas 01')
  await by(page, '.al-render', 'Раунд 2 из')
  await click(page, 'Кадр 1 · Повтор принят')
  await by(page, '.al-hint', 'Atlas 01')
  await page.getByLabel('Итог заявки').selectOption('noSlots')
  await page.locator('.al-entries button').first().click()
  await by(page, '.al-inspector', 'Места заняты')
  await save('JSON опыта', 'trial.json')
  const missed = page.locator('.al-cohort button[data-missed="true"]')
  check((await missed.count()) === 5, 'All newcomers without a payment')
  await missed.first().click()
  const selectedName = await missed.first().locator('span').textContent()
  await by(page, '.al-coverage .al-line', selectedName + ' · Без выплаты')
  await page.locator('.al-reasons button').first().click()
  await by(page, '.al-inspector', selectedName)
  const winner = page.locator('.al-cohort button[data-missed="false"]').first()
  const firstPaid = await winner.locator('b').textContent()
  await winner.click()
  await page.locator('.al-reasons button').filter({ hasText: 'Выплата' }).click()
  await page.waitForFunction(
    (n) => document.querySelector('[aria-label="Заказ для разбора"]').value === n,
    firstPaid,
  )
  await by(page, '.al-inspector', 'Выплата')
  await click(page, 'Параметры')
  await dialog(page).getByLabel('Правило допуска').selectOption('risk')
  await dialog(page).getByLabel('Опытные GPU').fill('4')
  await dialog(page)
    .getByRole('spinbutton', { name: /Лимит риска/ })
    .fill('0')
  await click(dialog(page), 'Применить к копии')
  await by(page, '.al-render', 'Раунд 1 из 25')
  await page.getByLabel('Перейти к раунду').selectOption('25')
  await by(page, '.al-render', 'Раунд 25 из 25')
  await click(page, 'Базовый пример')
  await by(page, '.al-tools', 'Пример')
  await link(page, 'Готовность GPU')
  await page.getByLabel('Профиль Aurora 01').selectOption('slow')
  await click(page, 'Проверить на копии')
  await by(page, '.al-inspect-info', 'Нет ответа в срок')
  await page.getByLabel('Время ожидания').fill('100')
  await click(page, 'Проверить на копии')
  await by(page, '.al-probe', 'ответ GPU')
  await page.getByLabel('Профиль Aurora 01').selectOption('late')
  await click(page, 'Проверить на копии')
  await by(page, '.al-inspect-info', 'аренда сорвётся')
  await link(page, 'Владельцы')
  await click(page, 'Общий адрес дома')
  await by(page, '.al-inspect-info', 'Каждые четыре')
  await click(page, 'Планировщик')
  await by(page, '.sr-rows', 'Неизвестен')
  check((await page.locator('.al-group').count()) === 2, 'Six newcomers must share two addresses')
  const overflow = await page.locator('.al-graph').evaluate((el) => el.scrollHeight - el.offsetHeight)
  check(overflow < 2, 'Map overflow')
  await click(page, 'Модель')
  await click(page, 'Повторный вход')
  await by(page, '.al-inspect-info', 'новые ключи')
  await page.getByLabel('Номер заказа для карты').selectOption('2')
  await by(page, '.al-graph', /1\s?021/)
  await link(page, 'Риск заказчика')
  await page.getByLabel('Правило с ограничением').selectOption('hybrid')
  await page.getByRole('spinbutton', { name: /Лимит риска/ }).fill('0.001')
  await click(page, 'Проверить лимит')
  await by(page, '.al-inspect-info', 'отказ до списания')
  check(
    (await page
      .locator('.al-stackbar span')
      .first()
      .evaluate((el) => el.offsetHeight)) > 0,
    'Reserve bar empty',
  )
  await click(page, 'Базовый пример')
  await by(page, '.al-tools', 'Пример')
  await link(page, 'Очередь допуска')
  await click(page, 'Новый запуск')
  await click(dialog(page), 'Пройти по шагам')
  await by(page, '.al-workflow', 'Подключите Aurora')
  const desktop = await tab('desktop')
  const operator = await tab('operator')
  const web = await tab('web')
  const clients = [page, web, operator, desktop]
  const desktopReserve = async () => {
    await click(desktop, 'Проверить резерв')
    await by(desktop, 'dialog', 'Лимит риска')
    await by(desktop, 'dialog', 'Ставка Aurora 01')
    await by(desktop, 'dialog', '0,104 ORV')
    check(await button(dialog(desktop), 'Подтвердить резерв').isDisabled(), 'Consent required')
    await dialog(desktop).getByRole('checkbox').check()
    await click(dialog(desktop), 'Подтвердить резерв')
    await by(page, '.al-workflow', 'Раунд 1')
  }
  await click(desktop, 'Подключить RTX 4080')
  await click(desktop, 'Проверить GPU')
  await click(operator, 'Задать ставку')
  await dialog(operator).getByLabel('Ставка за кадр').fill('0.103')
  await click(dialog(operator), 'Опубликовать ставку')
  await by(web, '.al-workflow', '0,103')
  await click(web, 'Создать заказ')
  await by(web, 'dialog', 'Итого к резерву')
  const operator2 = await tab('operator')
  await click(operator2, 'Изменить ставку')
  await click(operator, 'Изменить ставку')
  await dialog(operator).getByLabel('Ставка за кадр').fill('0.104')
  await click(dialog(operator), 'Опубликовать ставку')
  await by(web, 'dialog', 'Ставка изменилась')
  await by(operator2, 'dialog', 'Ставка изменилась')
  check(await button(dialog(web), 'Отправить в Desktop').isDisabled(), 'Web must review the changed terms')
  check(await button(dialog(operator2), 'Опубликовать ставку').isDisabled(), 'Stale bid')
  await click(dialog(operator2), 'Загрузить ставку')
  check(Number(await dialog(operator2).getByLabel('Ставка за кадр').inputValue()) === 0.104, 'New terms')
  await operator2.close()
  await click(dialog(web), 'Принять новую ставку')
  await dialog(web).getByLabel('Правило для заказа').selectOption('j1')
  await dialog(web).getByLabel('Лимит риска на заказ').fill('0.5')
  await click(dialog(web), 'Отправить в Desktop')
  await by(desktop, '.al-workflow', 'Подтвердите')
  const pending = await state()
  check(pending.net.admission.spec.empty === 1000 && pending.net.orders[0].count === 100, 'Matched job')
  check(
    !pending.summary.balance.reserved && pending.net.admission.spec.bid === 104000,
    'No premature reserve',
  )
  await desktopReserve()
  await click(page, 'Раунд 10')
  await by(page, '.al-render', 'Прогноз на конец раунда 10')
  await by(page, '.al-render', 'оплачено 0 из 100')
  await by(page, '.al-coverage', 'Прогноз')
  await click(page, 'К текущему раунду')
  await by(page, '.al-render', 'Сейчас')
  await click(page, 'Следующий раунд')
  await by(page, '.al-render', 'Раунд 2 из')
  await click(page, 'Раунд 3')
  await by(page, '.al-render', 'Прогноз на конец раунда 3')
  await click(page, 'К текущему раунду')
  await by(page, '.al-render', 'Сейчас')
  for (const p of clients) {
    await by(p, '.al-workflow', 'Раунд 2')
    await click(p, 'Раунд 1')
    await by(p, '.al-render', 'История')
    await by(p, '.al-inspector', 'Срыв аренды')
    await click(p, 'Заказ B201')
    await by(p, 'dialog', 'Базовое J1')
    await click(dialog(p), 'Закрыть окно')
    await click(p, 'Найти Aurora 01')
    await click(p, 'Открыть ноду')
    await by(p, 'dialog', 'Aurora 01')
    await click(dialog(p), 'Закрыть окно')
  }
  // Interrupt only the tab that switches from a larger copy to the common run.
  const delayed = await page.context().newPage()
  delayed.setDefaultTimeout(10000)
  delayed.on('pageerror', (e) => errors.push(e.message))
  await delayed.goto(url + '#/admission')
  await by(delayed, '.al-workflow', 'Раунд 2')
  await click(delayed, 'Параметры')
  await dialog(delayed).getByLabel('Опытные GPU').fill('40')
  await click(dialog(delayed), 'Применить к копии')
  await by(delayed, '.al-tools', 'Опытные GPU · 40')
  let release
  const hold = new Promise((resolve) => {
    release = resolve
  })
  const pendingReturn = delayed.waitForEvent('request', (req) => req.url() === url + 'api/network/admission')
  await delayed.route(
    '**/api/network/admission',
    async (route) => {
      await hold
      await route.fulfill({
        status: 503,
        contentType: 'application/json',
        body: JSON.stringify({ message: 'Нет расчёта сети.' }),
      })
    },
    { times: 1 },
  )
  await click(delayed, 'Вернуться к запуску')
  await pendingReturn
  try {
    check(
      !(await delayed.locator('.al-cohort,.al-grid,.al-workflow').count()),
      'A pending return displayed stale nodes',
    )
  } finally {
    release()
  }
  await by(delayed, '[role="alert"]', 'Нет расчёта сети.')
  check(
    !(await delayed.locator('.al-cohort,.al-grid,.al-workflow').count()),
    'A failed return displayed stale nodes',
  )
  await click(delayed, 'Повторить')
  await by(delayed, '.al-workflow', 'Раунд 2')
  await delayed
    .locator('.al-cohort')
    .getByRole('button', { name: /Nova 02/ })
    .click()
  await click(delayed, 'Открыть ноду')
  await by(delayed, 'dialog', 'Нода №11')
  await by(delayed, 'dialog', 'Nova 02')
  await delayed.close()
  await link(page, 'Аукционы')
  await by(page, '.sr-card', 'Выдача по правилу допуска')
  await link(page, 'К очереди допуска')
  await by(page, '.al-render', 'Раунд 2 из')
  await link(operator, 'Рынок')
  await click(operator, 'Заняты')
  const busy = operator.locator('.mx-offer .nl-jump').first()
  const frame = Number((await busy.innerText()).split('·')[1])
  check(frame > 0, 'No active lease in market')
  await busy.click()
  await by(operator, 'dialog .nl-pair strong', '№' + frame + ' ·')
  await click(dialog(operator), 'Закрыть окно')
  await link(operator, 'Рынок')
  await link(operator, 'К очереди допуска')
  await by(operator, '.al-render', 'Раунд 2 из')
  await link(web, 'Первая работа')
  await link(web, 'К очереди допуска')
  await by(web, '.al-render', 'Раунд 2 из')
  // Old screens must not request a missing market auction or change a running admission order.
  const nav = page.locator('.sr-side').getByRole('navigation', { name: 'Разделы' })
  const targets = await nav.getByRole('link').evaluateAll((links) => links.map((a) => a.hash))
  check(
    targets.length === 25 &&
      targets.includes('#/cloud') &&
      targets.includes('#/storage') &&
      targets.includes('#/inference'),
    'Unexpected number of simulator screens',
  )
  for (const target of targets) {
    await nav.locator('a[href="' + target + '"]').click()
    await nav.locator('a[aria-current="page"][href="' + target + '"]').waitFor()
    await page.locator('main h1').first().waitFor()
    await page.evaluate(
      () => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(() => resolve()))),
    )
    await fit(page)
  }
  await link(page, 'Очередь допуска')
  await by(page, '.al-render', 'Раунд 2 из')
  const source = await state()
  check(
    source.net.time === 5 && source.net.stats.expired === 7 && source.net.stats.paid === 11,
    'First lease settlement',
  )
  await click(page, 'Ветка')
  await dialog(page).getByLabel('Новое правило').selectOption('hybrid')
  await dialog(page)
    .getByRole('spinbutton', { name: /Лимит риска/ })
    .fill('0.01')
  await click(dialog(page), 'Создать ветку')
  await by(page, '.fa-verdict', 'Исходный запуск')
  check(!(await state()).summary.balance.reserved, 'A fork needs separate approval')
  await desktopReserve()
  await click(page, '×100')
  await click(page, 'Запустить')
  await by(page, '.al-workflow', 'Заказ выплачен')
  const end = await state()
  const original = await get('report/' + source.run)
  check(original.net.time === 5 && original.net.admission.spec.rule === 'j1', 'Branch rewrote its source')
  check(
    end.summary.parent === source.run && end.summary.balanced && !end.summary.balance.reserved,
    'Bad branch balance',
  )
  check(
    end.net.stats.paid === 100 && end.net.admission.riskUsed <= 10000 && end.net.admission.denied > 0,
    'Risk limit',
  )
  const events = (await get('report/' + end.run)).events.filter((e) => e.kind === 'payment')
  check(events.length === 100 && new Set(events.map((e) => e.frame)).size === 100, 'Repeated payout')
  for (const [i, p] of clients.entries()) {
    await by(p, '.al-workflow', 'Заказ выплачен')
    check(Number(await p.locator('[data-run]').getAttribute('data-run')) === end.run, 'Client diverged')
    await p.setViewportSize({ width: i % 2 ? 320 : 390, height: 844 })
    await fit(p)
    await p.getByRole('link', { name: 'Итог заказа' }).click()
    await by(p, '.al-waterfall', 'Срывы аренды')
    await fit(p)
    await p.setViewportSize({ width: 1440, height: 950 })
  }
  await link(desktop, 'Кошелёк')
  await by(desktop, '.sr-card', 'Пробы, срывы')
  await link(page, 'Сравнить запуски')
  await by(page, '.nl-report', 'Правило допуска')
  await by(page, '.nl-report', 'Базовое J1')
  await by(page, '.nl-report', 'Гибрид')
  await link(page, 'Серии опытов')
  await page.getByLabel('Число seed').selectOption('1000')
  await click(page, 'Добавить диапазон')
  await page.getByLabel('Число seed').selectOption('10000')
  await by(page, '.al-error', '70 000')
  check(await button(page, 'Начать серию').isDisabled(), 'Oversize launch')
  await click(page, 'Убрать диапазон')
  await click(page, 'Начать серию')
  await click(page, 'Пауза серии')
  await by(page, '.al-run', 'Пауза')
  await click(page, 'Продолжить')
  await click(page, 'Остановить')
  await click(dialog(page), 'Завершить сейчас')
  await by(page, '.al-run', 'Остановлена')
  await page.getByLabel('Число seed').selectOption('100')
  await click(page, 'Начать серию')
  await click(dialog(page), 'Заменить серию')
  await by(page, '.al-run', 'Завершена')
  await page.locator('.al-frequencies summary').press('Enter')
  const frequencies = await page.locator('.al-frequencies tbody tr td:first-of-type').allInnerTexts()
  check(
    frequencies.length === 21 && frequencies.reduce((a, x) => a + Number(x), 0) === 100,
    'Frequency table',
  )
  await page.locator('.al-frequencies summary').click()
  await save('CSV', 'series.csv')
  await save('JSON', 'series.json')
  await page.setViewportSize({ width: 320, height: 850 })
  await fit(page)
  await page.locator('.al-worst button').first().click()
  await by(page, '.fa-verdict', 'Серия №')
  await by(page, '.al-render', 'Раунд 1')
  await page.locator('.al-coverage').waitFor()
  await fit(page)
  check((await state()).revision === end.revision, 'Series changed shared state')
  await page.setViewportSize({ width: 1440, height: 960 })
  await click(page, 'Параметры')
  await dialog(page).getByLabel('Правило допуска').selectOption('j1')
  await dialog(page).getByLabel('Опытные GPU').fill('25')
  await dialog(page).getByLabel('Записей за раунд').fill('1')
  await dialog(page).getByLabel('Новички с GPU').fill('1')
  await dialog(page).getByLabel('Профиль Aurora 01').selectOption('late')
  await click(dialog(page), 'Применить к копии')
  await by(page, '.al-render', 'Раунд 1 из 5')
  await click(page, 'Новый запуск')
  await click(dialog(page), 'Открыть пример')
  await by(page, '.al-workflow', 'Раунд 1')
  await click(page, 'Найти Aurora 01')
  await click(page, 'Открыть ноду')
  await by(page, 'dialog', 'Проходит пробу и срывает аренду')
  await click(dialog(page), 'Закрыть окно')
  for (let t = 2; t <= 5; t++) {
    await click(page, 'Следующий раунд')
    await by(page, '.al-workflow', 'Раунд ' + t)
  }
  await link(page, 'Риск заказчика')
  await by(page, '.nl-kpi', 'Сверх 4 L · 0 с')
  await click(page, 'На шаг вперёд')
  await by(page, '.nl-kpi', 'Сверх 4 L · 1 с')
  await click(page.locator('.al-workflow'), 'Заказ B201')
  await click(dialog(page), 'Отменить заказ')
  await click(dialog(page), 'Подтвердить отмену')
  await by(page, '.al-workflow', 'Заказ отменён')
  const closed = await state()
  check(
    closed.net.time === 21 &&
      closed.summary.balanced &&
      closed.net.stats.paid === 99 &&
      !closed.summary.balance.reserved,
    'Late GPU or cancellation',
  )
  await by(page, '.nl-kpi', 'Сверх 4 L · 1 с')
  await link(page, 'Очередь допуска')
  await click(page, 'Раунд 4')
  await by(page, '.al-render', 'История')
  await click(page, 'Раунд 5')
  await by(page, '.al-render', 'Прогноз на конец раунда 5')
  await by(page, '.al-render', 'оплачено 99 из 100')
  check(!errors.length, JSON.stringify(errors))
  return 'ADMISSION_UI_OK'
}
