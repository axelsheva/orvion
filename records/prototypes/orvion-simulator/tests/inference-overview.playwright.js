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
  const by = (p, name) => p.getByRole('button', { name, exact: true })
  const click = (p, name) => by(p, name).click()
  const see = (p, name) => p.getByText(name, { exact: true }).first().waitFor()
  const text = (p, t) => p.getByText(t, { exact: false }).first().waitFor()
  const read = async () => (await page.request.get(base + '/api/network/state')).json()
  const initial = await read()
  const main = page.locator('main')
  const money = (n) =>
    (n / 1e6).toLocaleString('ru-RU', { minimumFractionDigits: 2, maximumFractionDigits: 6 })
  const open = async (path) => {
    await page.bringToFront()
    await page.goto(base + '/web#/' + path)
  }
  const clickLink = (target, name) => target.getByRole('link', { name, exact: true }).click()
  // Only the explicit link should change the target. A Render draft cannot adopt this ticket.
  const inspectPending = async (path, title, amount, submit) => {
    if (!initial.inference) return
    const balance = async () => {
      const s = await read()
      return [s.net.customers[0].available, s.summary.balance.reserved].join('/')
    }
    const before = await balance()
    const other = watch(await page.context().newPage())
    await other.setViewportSize({ width: 1440, height: 960 })
    const area = other.locator('main')
    await other.goto(base + '/web#/workspace')
    await see(area, title)
    await clickLink(area, 'К запросу')
    await other.waitForURL(base + '/web#/' + path)
    await see(area, title)
    await text(area, amount)
    check(await by(area, 'Отозвать').isEnabled(), 'No withdrawal in ' + path)
    await other.screenshot({
      path: 'review-' + path.split('/')[0] + '-request.png',
      animations: 'disabled',
      fullPage: true,
    })
    await other.goto(base + '/web#/workspace/new')
    await area.getByRole('heading', { name: 'Студия заказа', level: 1 }).waitFor()
    await see(area, title)
    check(!other.url().includes('ticket='), 'Render adopted a foreign ticket')
    check(await by(area, 'Отозвать').isEnabled(), 'No pending request in the Render studio')
    await other.goBack()
    await other.waitForURL(base + '/web#/' + path)
    await click(area, 'Отозвать')
    await by(area, 'Отозвать').waitFor({ state: 'hidden' })
    check((await balance()) === before, 'Withdrawal changed the wallet for ' + path)
    await other.close()
    await page.bringToFront()
    await main.getByText(title, { exact: true }).waitFor({ state: 'hidden' })
    await click(main, submit)
    await see(main, title)
  }
  const screen = async (p, name, width = 1440) => {
    await p.setViewportSize({ width, height: width <= 390 ? 844 : 960 })
    await p.evaluate(async () => {
      window.scrollTo(0, 0)
      await document.fonts.ready
    })
    await p.screenshot({
      path: 'inference-overview-' + name + '-' + width + '.png',
      animations: 'disabled',
      fullPage: true,
    })
  }
  const confirm = async (label) => {
    await desk.bringToFront()
    await by(desk, label).waitFor()
    await desk.getByRole('checkbox').first().check()
    await click(desk, label)
    await by(desk, label).waitFor({ state: 'hidden' })
    await page.bringToFront()
  }
  for (const p of [page, desk, service]) await p.setViewportSize({ width: 1440, height: 960 })
  await desk.goto(base + '/desktop#/connection')
  await click(desk, 'Получить код')
  const code = await desk.getByLabel('Код связи').innerText()
  await open('workspace/connect')
  await page.getByLabel('Одноразовый код').fill(code)
  await click(page, 'Подключить')
  await see(main, 'Обзор')
  await open('cloud')
  await clickLink(main, 'Развернуть из YAML')
  await clickLink(main, 'Рассчитать план')
  await see(main, '115,488 ORV')
  await page.getByLabel('Зарезервировать, ORV').fill('120')
  await click(main, 'Передать в Desktop')
  await inspectPending('cloud/plan', 'Cloud ждёт подтверждения', 'Внести 120,00 ORV', 'Передать в Desktop')
  await confirm('Подтвердить в Cloud')
  await see(main, 'Разместить реплики')
  await open('storage/new')
  await click(main, '2 · Расчёт')
  await see(main, '0,48 ORV')
  await click(main, 'Отправить в Desktop')
  await inspectPending('storage', 'Хранение ждёт подтверждения', 'Резерв 0,48 ORV', 'Отправить в Desktop')
  await desk.bringToFront()
  await desk.getByLabel('Тестовый файл').selectOption('atlas')
  await desk.getByLabel('Режим данных').selectOption('encrypted')
  await confirm('Подтвердить резерв')
  await main.getByRole('heading', { name: 'Реплики и проверки', level: 1 }).waitFor()
  const sum = (list) => list.reduce((n, o) => n + o.reserved, 0)
  const own = initial.net.orders.filter((o) => o.customer === 1)
  const reserve = sum(own)
  const current = async () => {
    await open('workspace')
    await see(main, 'Обзор')
    await main.locator('.metric').first().waitFor()
  }
  await current()
  const baseline = await read()
  check(reserve > 0 && reserve < sum(initial.net.orders), 'Need two studios')
  check(
    baseline.storage.totals.held === 480000 &&
      baseline.cloud?.revision === 1 &&
      baseline.summary.balance.reserved - initial.summary.balance.reserved === 120480000,
    'Expected the three services',
  )
  const total = main.locator('.metric').filter({ hasText: 'В резерве' }).locator('b')
  await text(total, money(reserve + (initial.inference ? 120480000 : 0)))
  await screen(page, 'three')
  await screen(page, 'three', 390)
  await desk.bringToFront()
  await text(desk, money(reserve + 120480000))
  await screen(desk, 'desktop-three')
  if (!initial.inference) {
    check(!errors.length, errors.join(' · '))
    return 'INFERENCE_OVERVIEW_BEFORE'
  }
  await page.setViewportSize({ width: 1440, height: 960 })
  await page.bringToFront()
  const services = main.getByRole('navigation', { name: 'Резерв по услугам' })
  await services.getByRole('link', { name: /Инференс/ }).click()
  await clickLink(main, 'Новый запуск')
  await click(main, 'Передать в Desktop')
  await desk.bringToFront()
  await desk.getByLabel('Тестовый вход').selectOption('brief')
  await desk.getByLabel('Режим данных').selectOption('encrypted')
  await click(desk, 'Провести пробу · 0 ORV')
  await see(desk, 'Проба прошла · 0 ORV')
  await confirm('Подтвердить резерв')
  await click(main, 'Выполнить 9 запросов')
  await see(main, 'Сдать ответ №10')
  await current()
  const now = await read(),
    wallet = now.net.customers[0]
  const held = reserve + 120480000 + 1810000
  check(now.inference.totals.held === 1810000, 'Inference hold')
  check(now.summary.balance.reserved - sum(now.net.orders) + reserve === held, 'Other studio included')
  await text(total, money(held))
  await text(main, 'Начальный резерв 10,00 ORV')
  for (const [label, n] of [
    ['Рендер', reserve],
    ['Cloud', 120000000],
    ['Хранение', 480000],
    ['Инференс', 1810000],
  ]) {
    await text(services.getByRole('link', { name: new RegExp(label) }), money(n))
  }
  await screen(page, 'all')
  await screen(page, 'all', 390)
  await page.setViewportSize({ width: 1440, height: 960 })
  await desk.bringToFront()
  await text(desk, money(held))
  await clickLink(desk.locator('main'), 'Кошелёк')
  const account = desk.locator('.nl-account')
  await text(account, money(held))
  await text(account, money(wallet.available))
  await screen(desk, 'all-wallet')
  await desk.getByLabel('Кошелёк заказчика').selectOption('2')
  await text(account, money(sum(now.net.orders.filter((o) => o.customer === 2))))
  check(!(await desk.getByText('Журнал инференса', { exact: true }).count()), 'Wrong studio')
  await service.goto(base + '/#/economy')
  const first = service.locator('.nl-customer').filter({ hasText: wallet.name })
  await text(first, money(held))
  await text(first, money(wallet.available))
  await see(service, 'Баланс сходится')
  await screen(service, 'all-economy')
  await page.bringToFront()
  for (const [label, target] of [
    ['Cloud', 'Приложения'],
    ['Хранение', 'Файлы'],
    ['Инференс', 'Запуски'],
    ['Рендер', 'Расходы и споры'],
  ]) {
    await services.getByRole('link', { name: new RegExp(label) }).click()
    await main.getByRole('heading', { name: target, exact: true, level: 1 }).waitFor()
    await see(page, 'Desktop на связи')
    if (label !== 'Рендер') {
      await page.goBack()
      await see(main, 'Обзор')
    }
  }
  check(!(await main.getByText('Суммы расходятся').count()), 'False billing difference')
  const download = page.waitForEvent('download')
  await click(main, 'Скачать CSV')
  const csv = await download
  await csv.saveAs('render-only.csv')
  check((await read()).revision === now.revision, 'Reading service totals changed the wallet')
  check(!errors.length, errors.join(' · '))
  return 'INFERENCE_OVERVIEW_OK'
}
