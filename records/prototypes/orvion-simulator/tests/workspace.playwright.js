async (page) => {
  const base = new URL(page.url()).origin
  const errors = []
  const observe = (p) => {
    p.on('pageerror', (e) => errors.push(e.message))
    p.setDefaultTimeout(6500)
  }
  observe(page)
  const check = (ok, msg) => {
    if (!ok) throw Error(msg)
  }
  const by = (p, role, name) => p.getByRole(role, { name, exact: true })
  const button = (p, name) => by(p, 'button', name)
  const link = (p, name) => by(p, 'link', name)
  const click = (p, name) => button(p, name).click()
  const visit = (p, name) => link(p, name).click()
  const see = async (p, t) => p.getByText(t, { exact: true }).first().waitFor()
  const dialog = (p) => p.getByRole('dialog')
  const main = page.locator('main')
  const caps = [320, 390, 768, 1024, 1440]
  const capture = async (p, label, width = 1440) => {
    await p.setViewportSize({ width, height: width < 600 ? 844 : width === 768 ? 1024 : 960 })
    const problems = await p.evaluate(async () => {
      await document.fonts.ready
      window.scrollTo(0, 0)
      await new Promise(requestAnimationFrame)
      const bad = []
      if (document.documentElement.scrollWidth > innerWidth + 1) bad.push('page')
      for (const e of document.querySelectorAll(
        'main button, main a, main input, main select, dialog button, dialog a, dialog input, dialog select',
      )) {
        if (!e.offsetHeight) continue
        const b = e.getBoundingClientRect()
        if (
          b.left < -1 ||
          b.right > innerWidth + 1 ||
          (e.matches('button') && e.scrollWidth > e.clientWidth + 3)
        )
          bad.push((e.innerText || e.getAttribute('aria-label') || e.className).slice(0, 60))
      }
      return bad
    })
    check(!problems.length, label + ' @ ' + width + ' clipped ' + problems.join(', '))
    await p.screenshot({ path: label + '-' + width + '.png', animations: 'disabled' })
  }
  const gallery = async (p, stem) => {
    for (const mode of ['light', 'dark']) {
      if (mode === 'dark') await click(p, 'Тёмная тема')
      for (const w of caps) await capture(p, stem + '-' + mode, w)
    }
    await click(p, 'Светлая тема')
  }
  const popup = async (p, name) => {
    const tab = p.waitForEvent('popup')
    await visit(p, name)
    const other = await tab
    observe(other)
    await other.waitForLoadState()
    return other
  }
  const read = async () => page.evaluate(async () => (await (await fetch('/api/network/state')).json()).net)
  const save = async (name, path) => {
    await button(main, name).waitFor()
    const dl = page.waitForEvent('download')
    await click(main, name)
    const f = await dl
    check(!(await f.failure()), 'Download failed ' + path)
    await f.saveAs(path)
  }
  await page.goto(base + '/web')
  await see(page, 'Обзор сети')
  const original = await read()
  const start = original.customers[0].available
  const count = original.orders.length
  check(!(await main.innerText()).includes('Studio 01'), 'private account before pairing')
  await capture(page, 'public')
  await click(main, 'Подключить Desktop')
  const desktop = await popup(page, 'Открыть Desktop')
  await click(desktop, 'Получить код')
  const code = async () => desktop.getByLabel('Код связи').innerText()
  const enter = async (s) => {
    await dialog(page).getByLabel('Одноразовый код').fill(s)
    await click(dialog(page), 'Подключить')
  }
  const first = await code()
  await click(desktop, 'Новый код')
  await desktop.getByText(first, { exact: true }).waitFor({ state: 'hidden' })
  await enter(first)
  await dialog(page).getByText('Код не подходит', { exact: false }).waitFor()
  await capture(page, 'expired')
  const used = await code()
  await enter(used)
  await link(page, 'Новый заказ').waitFor()
  // Revoke the old link and pair again from a second pair of tabs.
  // An open confirmation must never transfer to the new grant.
  await click(page, 'Связь с Desktop')
  await click(dialog(page), 'Отключить Desktop')
  await click(desktop, 'Отозвать доступ')
  await button(desktop, 'Отозвать').waitFor()
  const otherWallet = await page.context().newPage()
  observe(otherWallet)
  await otherWallet.goto(base + '/desktop#/connection')
  await click(otherWallet, 'Отозвать доступ')
  await click(otherWallet, 'Отозвать')
  await click(otherWallet, 'Получить код')
  const renewed = await otherWallet.getByLabel('Код связи').innerText()
  const web2 = await page.context().newPage()
  observe(web2)
  await web2.goto(base + '/web')
  await click(web2, 'Подключить Desktop')
  await dialog(web2).getByLabel('Одноразовый код').fill(renewed)
  await click(dialog(web2), 'Подключить')
  await link(web2, 'Новый заказ').waitFor()
  await web2.close()
  await otherWallet.close()
  await desktop.bringToFront()
  await button(desktop, 'Отозвать').waitFor({ state: 'hidden' })
  await button(desktop, 'Отозвать доступ').waitFor()
  await page.bringToFront()
  await page.locator('.link-state:not(.disconnected)').waitFor()
  await button(dialog(page), 'Отозвать доступ').waitFor({ state: 'hidden' })
  if (await dialog(page).isVisible()) await page.keyboard.press('Escape')
  await gallery(page, 'overview')
  await visit(page, 'Все заказы')
  const search = main.getByRole('searchbox').or(main.getByPlaceholder('Название или номер'))
  await search.fill('B205')
  check((await main.locator('.rw-order-row:not(.rw-labels)').count()) === 1, 'filter by job id')
  await visit(page, 'Новый заказ')
  await see(main, 'Выберите сцену')
  await capture(page, 'scene')
  await click(main, 'К параметрам')
  await main.getByLabel('Последний кадр').fill('10001')
  await click(main, 'К пробам')
  await main.getByText('Укажите от 1 до 10 000', { exact: false }).waitFor()
  await main.getByLabel('Последний кадр').fill('100')
  await click(main, 'К пробам')
  await main.getByLabel('Имитировать расхождение проб').check()
  await click(main, 'Запустить две пробы')
  await see(main, 'Пробы различаются')
  check(await button(main, 'Рассчитать').isDisabled(), 'trial mismatch did not block')
  await capture(page, 'mismatch')
  await click(main, 'Повторить пробы')
  await see(main, 'Пробы совпали')
  const drawing = (src) =>
    decodeURIComponent(src)
      .split('<g fill="#fff" font-family=')[0]
      .replace(/<title>.*?<\/title>/, '')
  const trialImage = drawing(await main.getByAltText('Проба 1').getAttribute('src'))
  check(trialImage.includes('<svg'), 'trial uses the cover instead of the rendered frame')
  await click(main, 'Рассчитать')
  const tiers = main.locator('.rw-tier')
  await tiers.last().waitFor()
  check((await tiers.count()) === 3, 'three prices')
  const before = await tiers.last().innerText()
  await main.getByLabel('Бюджет, ORV').fill('10')
  await main.getByText('Нет подходящих GPU.', { exact: false }).waitFor()
  check(await button(main, 'К условиям').isDisabled(), 'invalid price still actionable')
  await main.getByLabel('Бюджет, ORV').fill('16')
  await tiers.last().waitFor()
  check((await tiers.last().innerText()) !== before, 'budget did not refresh offers')
  await main.getByLabel('Бюджет, ORV').fill('25')
  await main.getByLabel('Запас на риск, ORV').fill('0,05')
  await tiers.last().waitFor()
  check((await tiers.last().innerText()) !== before, 'risk did not affect reserve')
  await main.getByLabel('Запас на риск, ORV').fill('0,02')
  await tiers.last().waitFor()
  await gallery(page, 'studio')
  await tiers.first().click()
  await tiers.nth(1).click()
  const submit = async (waitForWeb = true) => {
    await click(main, 'К условиям')
    check(await button(main, 'Отправить в Desktop').isDisabled(), 'public consent missing')
    await main.getByRole('checkbox').check()
    await click(main, 'Отправить в Desktop')
    if (waitForWeb) await see(main, 'Заказ ждёт подтверждения')
    await button(desktop, 'Подтвердить резерв').waitFor()
    check(await button(desktop, 'Подтвердить резерв').isDisabled(), 'wallet consent missing')
  }
  const confirm = async (name) => {
    await desktop.getByLabel('Я сверил адрес Web', { exact: false }).check()
    await click(desktop, name)
  }
  await submit()
  await page.locator('aside').getByRole('link', { name: 'Студия заказа', exact: true }).click()
  await see(main, 'Заказ ждёт подтверждения')
  await desktop.getByText('Источник · ' + base, { exact: true }).waitFor()
  const draft = await read()
  check(
    draft.customers[0].available === start && draft.orders.length === count,
    'unsigned draft caused debit',
  )
  await click(desktop, 'Отклонить')
  await see(main, 'Desktop отклонил запрос')
  check((await read()).customers[0].available === start, 'decline caused debit')
  await click(main, 'Вернуться к расчёту')
  // Desktop can decide before Web sees either the propose response or a pending status.
  let finish
  const delayed = new Promise((resolve) => {
    finish = resolve
  })
  const missProposal = async (route) => {
    if (route.request().postDataJSON().action.type !== 'propose') return route.continue()
    await route.fetch()
    await delayed
    await route.abort()
  }
  await page.route('**/api/network/panel', missProposal)
  await submit(false)
  const resumeUrl = page.url()
  await page.locator('aside').getByRole('link', { name: 'Студия заказа', exact: true }).click()
  const second = await page.context().newPage()
  observe(second)
  await second.goto(base + '/web#/workspace/new')
  await see(second, 'Заказ ждёт подтверждения')
  await second.reload()
  await see(second, 'Заказ ждёт подтверждения')
  await second.close()
  for (const term of [
    'Работа GPU',
    'Споры',
    'Комиссии',
    'Запас на повторы',
    'Проверка и возражение',
    'Решение спора',
  ])
    await see(desktop, term)
  await desktop.getByText('Участники видят номер заказа', { exact: false }).waitFor()
  await capture(desktop, 'approval', 320)
  await capture(desktop, 'approval')
  // Lose the acknowledgement after the server accepts. The next read must recover the old outcome.
  let drop = true
  const lose = async (route) => {
    const { action } = route.request().postDataJSON()
    if (drop && action.type === 'decide') {
      drop = false
      await route.fetch()
      await route.abort()
    } else await route.continue()
  }
  await desktop.route('**/api/network/panel', lose)
  await confirm('Подтвердить резерв')
  await click(desktop, 'Проверить исход')
  finish()
  await click(page, 'Проверить исход')
  await page.unroute('**/api/network/panel', missProposal)
  check(!(await button(main, 'Отправить в Desktop').isVisible()), 'accepted order can be sent again')
  await desktop.unroute('**/api/network/panel', lose)
  await see(desktop, 'Desktop подтвердил запрос')
  await desktop.reload()
  await see(desktop, 'Desktop подтвердил запрос')
  await button(page, 'До проверки').waitFor()
  const placed = await read(),
    o = placed.orders.at(-1)
  check(
    o.render &&
      placed.orders.length === count + 1 &&
      start - placed.customers[0].available === o.budget &&
      o.reserved === o.budget,
    'wallet applied a wrong reserve',
  )
  check(
    o.count === 100 && o.title === 'Лунный мост' && o.render.offer.terms.strategy === 'value',
    'confirmed terms changed',
  )
  const operator = await popup(page, 'Заказ в Operator')
  const sim = await popup(page, 'Заказ в Simulator')
  const job = 'B' + (200 + o.id)
  for (const p of [sim, operator])
    await dialog(p)
      .getByText(job + ' · ' + o.title, { exact: true })
      .waitFor()
  await click(main, 'До проверки')
  await link(main, 'Проверить кадр').waitFor()
  await gallery(page, 'monitor')
  const grid = main.locator('.rw-map')
  check((await grid.locator('[tabindex="0"]').count()) === 1, 'map tab stops')
  await grid.locator('[tabindex="0"]').press('ArrowRight')
  const focus = () => page.evaluate(() => document.activeElement?.getAttribute('aria-label') || '')
  check((await focus()).startsWith('Кадр 2,'), 'arrow key')
  await page.keyboard.press('Enter')
  await see(dialog(page), 'Кадр 2')
  await page.keyboard.press('Escape')
  await dialog(page).waitFor({ state: 'hidden' })
  check((await focus()).startsWith('Кадр 2,'), 'Escape did not return focus')
  await click(main, 'Список')
  await see(main, 'Кадр 1')
  await click(main, 'Карта')
  await visit(main, 'Проверить кадр')
  await button(dialog(page), 'Возразить').waitFor()
  const sample = drawing(await dialog(page).getByAltText('Образец кадра 1').getAttribute('src'))
  check(sample === trialImage, 'first frame does not match trial')
  await capture(page, 'frame')
  await click(dialog(page), 'Возразить')
  await click(dialog(page), 'Отправить возражение в Desktop')
  await see(page, 'Возражение ждёт подтверждения')
  await button(desktop, 'Подтвердить возражение').waitFor()
  check((await read()).orders.at(-1).costs.panels === 0, 'premature charge')
  await confirm('Подтвердить возражение')
  // The latest receipt now refers to the dispute. The original order still owns its ticket.
  const resumed = await page.context().newPage()
  observe(resumed)
  await resumed.goto(resumeUrl)
  await button(resumed, 'К повтору кадра 37').waitFor()
  check(resumed.url().includes('/workspace/job/' + o.id), 'restored a different order')
  await resumed.close()
  await visit(main, 'К спору')
  await see(main, 'Идёт спор')
  await see(main, job + ' · Кадр 1')
  check(page.url().includes('dispute='), 'dispute number lost')
  await link(main, 'Все споры').waitFor()
  await capture(page, 'objection')
  await visit(main, 'К рендеру')
  await click(main, 'К повтору кадра 37')
  await link(main, 'Показать попытки').waitFor()
  await click(main, 'До завершения')
  await see(main, 'Завершён')
  await visit(main, 'Показать попытки')
  await see(dialog(page), 'Поздний результат отклонён')
  await see(dialog(page), 'Попыток 2 · Оплат 1')
  await capture(page, 'recovery')
  await page.keyboard.press('Escape')
  const final = await read()
  const done = final.orders.at(-1)
  const charges = Object.values(done.costs).reduce((s, n) => s + n, 0)
  check(
    done.paid === 100 &&
      done.reserved === 0 &&
      done.budget === done.spent + done.returned + charges &&
      done.costs.panels > 0,
    'unbalanced order',
  )
  const amount = (n) =>
    (n / 1e6).toLocaleString('ru-RU', { minimumFractionDigits: 2, maximumFractionDigits: 6 }) + ' ORV'
  const plain = (s) => s.replace(/\s+/g, ' ')
  for (const p of [operator, sim]) {
    await see(dialog(p), 'Оплачено 100 из 100')
    const text = plain(await dialog(p).innerText())
    for (const a of [done.budget, done.spent, done.returned, done.spent + charges])
      check(text.includes(plain(amount(a))), 'shared settlement ' + a)
  }
  await desktop.locator('main').getByRole('link', { name: 'Кошелёк', exact: true }).click()
  const wallet = desktop.locator('.nl-account')
  await wallet.waitFor()
  check(
    plain(await wallet.innerText()).includes(plain(amount(final.customers[0].available))),
    'desktop available',
  )
  await visit(main, 'Результаты')
  await button(main, 'Получить 100 кадров').waitFor()
  await main.locator('.rw-viewer img').waitFor()
  await page.bringToFront()
  await gallery(page, 'results')
  await click(main, 'Сравнить')
  await main.locator('.rw-viewer img').nth(1).waitFor()
  const urls = await main.locator('.rw-viewer img').evaluateAll((a) => a.map((e) => e.src))
  check(new Set(urls).size === 2, 'comparison repeated frame')
  await capture(page, 'compare')
  await click(main, 'Воспроизвести')
  await main.locator('.rw-viewer:not(.compare) img:not([alt="Кадр 1"])').waitFor()
  await click(main, 'Пауза')
  await main.getByLabel('С кадра', { exact: true }).fill('2')
  await main.getByLabel('По кадр', { exact: true }).fill('5')
  await click(main, 'Получить 4 кадра')
  await see(main, 'Диапазон получен')
  await save('Скачать ZIP', 'range.zip')
  await main.getByLabel('С кадра', { exact: true }).fill('1')
  await main.getByLabel('По кадр', { exact: true }).fill('100')
  await click(main, 'Докачать 96 кадров')
  await click(main, 'Пауза загрузки')
  await main.getByText('Пауза. Проверенные файлы', { exact: false }).waitFor()
  await main.getByRole('checkbox', { name: /Имитировать ошибку кадра 37/ }).check()
  await main.getByRole('button', { name: /^Докачать/ }).click()
  await button(main, 'Докачать 1 кадр').waitFor()
  await see(main, 'Файл не прошёл сверку · Кадр 37')
  check(await button(main, 'Скачать ZIP').isDisabled(), 'incomplete ZIP allowed')
  await click(main, 'Не получены')
  await see(main, 'Кадр 37')
  await capture(page, 'damaged')
  await page.reload()
  await button(main, 'Докачать 1 кадр').waitFor()
  check(/Получено\s+99\b/.test(await main.innerText()), 'verified receipts lost')
  await page.locator('aside').getByRole('link', { name: 'Обзор', exact: true }).click()
  const missing = main.locator('.rw-ready').filter({ hasText: 'Получено 99 из 100' })
  await missing.click()
  await main.locator('.rw-viewer img[alt="Кадр 37"]').waitFor()
  check((await button(main, 'Не получены').getAttribute('aria-pressed')) === 'true', 'wrong file filter')
  await click(main, 'Докачать 1 кадр')
  await see(main, 'Все файлы получены')
  await click(main, 'К галерее')
  check(/Получено\s+100\b/.test(await main.innerText()), 'missing receipt')
  await save('Скачать ZIP', 'render.zip')
  await main.getByLabel('Кадр для просмотра').fill('1')
  await click(main, 'Показать')
  await save('Скачать кадр 1', 'frame.svg')
  check(
    JSON.stringify((await read()).orders.at(-1)) === JSON.stringify(done),
    'receiving files changed order',
  )
  await visit(main, 'Сверить расходы')
  await button(main, 'Скачать CSV').waitFor()
  await gallery(page, 'billing')
  await visit(main, 'Споры')
  await see(main, 'Кадр принят')
  await see(main, job + ' · Кадр 1')
  await visit(main, 'Резервы')
  await see(main, 'Суммы совпадают')
  await capture(page, 'settlement')
  await save('Скачать CSV', 'billing.csv')
  await click(page, 'Связь с Desktop')
  await click(dialog(page), 'Отключить Desktop')
  await click(dialog(page), 'Отозвать доступ')
  await see(page, 'Обзор сети')
  check(!(await main.innerText()).includes('Studio 01'), 'revoke exposed account')
  await click(main, 'Подключить Desktop')
  await enter(used)
  await dialog(page).getByText('Код не подходит', { exact: false }).waitFor()
  await page.keyboard.press('Escape')
  await visit(main, 'Рынок GPU')
  await see(page, 'Рынок вычислений')
  await visit(page, 'Кабинет Web')
  await see(page, 'Обзор сети')
  const cloud = await popup(page, 'Cloud · демо')
  await cloud.locator('main h1').first().waitFor()
  check(cloud.url().includes('standalone=1#/cloud'), 'Cloud route')
  const old = await popup(page, 'Автономное демо')
  await old.locator('main h1').first().waitFor()
  check(old.url().includes('standalone=1#/orders'), 'standalone route')
  check(!errors.length, errors.join(' | '))
  return 'RENDER_WORKSPACE_UI_OK'
}
