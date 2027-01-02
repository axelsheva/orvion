async (page) => {
  const url = new URL(page.url()).origin + '/'
  const errors = []
  const observe = (p) => {
    p.setDefaultTimeout(6500)
    p.on('pageerror', (e) => errors.push(String(e)))
    p.on('console', (m) => {
      if (m.type() === 'error') errors.push(m.text())
    })
  }
  const expect = (ok, msg) => {
    if (!ok) throw new Error(msg)
  }
  const btn = (p, name) => p.getByRole('button', { name, exact: true })
  const click = (p, name) => btn(p, name).click()
  const link = (p, name) => p.getByRole('link', { name, exact: true }).first().click()
  const dialog = (p) => p.getByRole('dialog').last()
  const heading = (p, name) => p.getByRole('heading', { level: 1, name, exact: true }).waitFor()
  observe(page)
  await page.setViewportSize({ width: 1360, height: 900 })
  await page.goto(url)
  await heading(page, 'Обзор сети')
  await click(page, 'На шаг вперёд')
  await page.getByText('00:00:19', { exact: true }).first().waitFor()
  await click(page, 'Нода 1 · Atlas 01')
  await dialog(page).getByText('RTX', { exact: false }).first().waitFor()
  const newTab = async (path) => {
    const tab = await page.context().newPage()
    observe(tab)
    await tab.goto(url + path)
    await tab.locator('[data-run]').waitFor()
    return tab
  }
  const all = async (n) =>
    Promise.all([page, web, operator, desktop].map((p) => p.locator('[data-run="' + n + '"]').waitFor()))
  const fill = async (p, label, v) => p.getByLabel(label, { exact: false }).first().fill(String(v))
  const wait = async (p, where, txt) => p.locator(where).filter({ hasText: txt }).first().waitFor()
  const snapshot = async () =>
    await page.evaluate(async () => await (await fetch('/api/network/state')).json())
  const downloads = async (name, file) => {
    const start = page.waitForEvent('download')
    await click(page, name)
    const download = await start
    expect(!(await download.failure()), 'download ' + file)
    await download.saveAs(file)
  }
  const old = (await snapshot()).run
  const nodeLink = dialog(page).getByRole('link', { name: 'Открыть в Operator' })
  const nodePath = await nodeLink.getAttribute('href')
  // This suite operates the original network lab. The default Web route is covered by workspace.
  const web = await newTab('web#/orders'),
    desktop = await newTab('desktop'),
    operator = await newTab(nodePath.slice(url.length))
  await all(old)
  await wait(operator, 'dialog', 'Atlas 01')
  // Two open editors must not overwrite one another after a live update.
  await click(dialog(operator), 'Изменить')
  await click(dialog(page), 'Изменить')
  await fill(dialog(page), 'Название', 'Atlas — черновик')
  await fill(dialog(operator), 'Ставка за кадр', 0.19)
  await click(dialog(operator), 'Сохранить изменения')
  await wait(operator, '.nl-node-row', '0,19')
  await wait(page, 'dialog', 'Параметры изменились')
  expect(await btn(dialog(page), 'Сохранить изменения').isDisabled(), 'Stale form can overwrite a newer rate')
  await click(dialog(page), 'Загрузить актуальные параметры')
  expect(
    (await dialog(page).getByLabel('Ставка за кадр', { exact: false }).inputValue()) === '0.19',
    'Stale price after reload',
  )
  await fill(dialog(page), 'Название', 'Atlas — тест')
  await click(dialog(page), 'Сохранить изменения')
  await wait(operator, '.nl-node-row', 'Atlas — тест')
  expect((await snapshot()).net.nodes[0].rate === 190000, 'Concurrent price change was lost')
  await link(page, 'Сценарии')
  await click(page, 'Штатная работа')
  await fill(page, 'Вычислительные ноды', 2)
  await fill(page, 'Нод каждой другой роли', 0)
  await fill(page, 'Заказчики', 1)
  await page.locator('.nl-settings').getByLabel('Заказы', { exact: true }).fill('0')
  await click(page, 'Создать запуск')
  await all(old + 1)
  await heading(page, 'Обзор сети')
  for (const [key, label] of [
    ['storage', 'Архив'],
    ['hosting', 'Сервер'],
    ['validator', 'Проверка'],
    ['compute', 'Рендер'],
  ]) {
    await click(operator, 'Добавить ноду')
    const box = dialog(operator)
    await box.getByRole('combobox', { name: 'Роль', exact: true }).selectOption(key)
    await fill(box, 'Название', label)
    await click(box, 'Создать ноду')
    await click(
      operator,
      'Открыть ноду ' + { storage: 3, hosting: 4, validator: 5, compute: 6 }[key] + ' · ' + label,
    )
    await click(dialog(operator), 'Изменить')
    await fill(dialog(operator), 'Название', label + ' 02')
    await click(dialog(operator), 'Сохранить изменения')
    await wait(operator, '.nl-node-row', label + ' 02')
  }
  await click(operator, 'Сгенерировать')
  await fill(dialog(operator), 'Количество', 2)
  await click(dialog(operator), 'Добавить группу')
  await btn(page, 'Нода 8 · Mira 08').waitFor()
  await click(web, 'Создать заказ')
  const form = dialog(web)
  await fill(form, 'Название проекта', 'Рассеянный свет')
  await fill(form, 'Количество кадров', 60)
  await fill(form, 'Аренда кадра', 8)
  await click(form, 'Отправить в Desktop')
  await wait(web, 'dialog', 'Запрос отправлен')
  await click(
    desktop.locator('section.nl-data').filter({ hasText: 'Запросы всех заказчиков' }),
    'Заказ B201 · Рассеянный свет',
  )
  const approve = btn(dialog(desktop), 'Подтвердить резерв')
  expect(await approve.isDisabled(), 'Reserve requires consent')
  await dialog(desktop).getByRole('checkbox').check()
  await approve.click()
  await wait(web, 'dialog', 'В работе')
  await click(dialog(web), 'Закрыть')
  await click(operator, 'Открыть ноду 1 · Atlas 01')
  await click(dialog(operator), 'Отключить')
  await wait(operator, 'dialog', 'Нет связи')
  await click(dialog(operator), 'Закрыть окно')
  await click(page, '×10')
  await click(page, 'Запустить')
  await btn(page, 'Пауза').waitFor()
  await page.waitForFunction(() => document.querySelector('.nl-time time')?.textContent >= '00:00:02')
  await click(page, 'Пауза')
  await click(page, '×100')
  await click(page, 'Запустить')
  await wait(page, '.sr-heading', 'Завершён')
  const result = await snapshot()
  expect(result.net.stats.paid === 60 && result.net.stats.late > 0, 'Automatic handoff')
  expect(
    result.net.nodes.every((n) => n.kind === 'compute' || n.earned === 0),
    'Wrong role paid',
  )
  expect(result.summary.balance.reserved === 0, 'Leftover reserve')
  for (const p of [web, operator, desktop]) {
    await p.reload()
    await p.locator('[data-run="' + (old + 1) + '"]').waitFor()
  }
  await wait(web, '.nl-order-row', 'Выплачен')
  const cash = (n) =>
    (n / 1e6).toLocaleString('ru-RU', { minimumFractionDigits: 2, maximumFractionDigits: 6 })
  for (const key of ['paid', 'returned'])
    await wait(desktop, '.nl-account-totals', cash(result.summary.balance[key]))
  await wait(operator, '.nl-kpi', cash(result.summary.balance.paid))
  await link(page, 'История')
  await page.locator('.nl-timecard').waitFor()
  await click(page, 'Сбои и споры')
  await wait(page, '.nl-event', 'Поздний результат')
  await page.locator('.nl-event').filter({ hasText: 'Поздний результат' }).first().click()
  await wait(page, '.nl-inspect', 'LEASE_EXPIRED')
  await click(page, 'Показать все попытки')
  await wait(page, '.nl-event', 'Кадр оплачен')
  const attempts = await page.locator('.nl-event small').allTextContents()
  expect(
    attempts.length >= 5 && attempts.every((text) => /Кадр 1(?: ·|$)/.test(text)),
    'Frame 1 filter included unrelated events: ' + attempts.join(', '),
  )
  await click(page, 'Создать ветку')
  await click(dialog(page), 'Создать ветку')
  await all(old + 2)
  await link(page, 'Результаты')
  await page.getByRole('combobox', { name: 'Основной запуск' }).selectOption(String(old + 1))
  await wait(page, '.nl-report', 'Сравнение запусков')
  await downloads('Скачать JSON', 'run.json')
  await downloads('CSV', 'run.csv')
  await click(page, 'Повторить запуск')
  await click(dialog(page), 'Повторить запуск')
  await all(old + 3)
  expect((await snapshot()).summary.balance.paid === result.summary.balance.paid, 'Wrong replay')
  for (const tab of [web, desktop, operator]) await tab.close()
  for (const theme of ['Тёмная тема', 'Светлая тема']) {
    await click(page, theme)
    for (const name of ['Ноды', 'Заказы', 'Экономика', 'Сценарии', 'История', 'Результаты', 'Обзор сети']) {
      await link(page, name)
      await heading(page, name)
    }
  }
  await page.setViewportSize({ width: 375, height: 820 })
  await click(page, 'Открыть меню')
  await link(dialog(page), 'Сценарии')
  await heading(page, 'Сценарии')
  expect(
    await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth),
    'Mobile page overflow',
  )
  expect(!errors.length, errors.join('\n'))
  return 'NETWORK_UI_OK'
}
