async (page) => {
  const base = new URL(page.url()).origin + '/'
  const errors = []
  page.on('pageerror', (e) => errors.push(e.message))
  page.on('console', (m) => {
    if (m.type() === 'error') errors.push(m.text())
  })
  page.setDefaultTimeout(8000)
  const check = (ok, msg) => {
    if (!ok) throw new Error(msg)
  }
  const click = async (name) => page.getByRole('button', { name, exact: true }).click()
  const cases = [
    ['Обзор сети', 'Обзор сети', '.nl-topology'],
    ['Ноды', 'Ноды', '.nl-node-row'],
    ['Заказы', 'Заказы', '.nl-order-row'],
    ['Экономика', 'Экономика', '.nl-ring'],
    ['Сценарии', 'Сценарии', '.nl-settings'],
    ['История', 'История', '.nl-timecard'],
    ['Результаты', 'Результаты', '.nl-report'],
    ['Рынок', 'Рынок вычислений', '.mx-area'],
    ['Аукционы', 'Аукционы', 'button.mx-bid'],
    ['Репутация', 'Репутация нод', 'button.mx-rep'],
    ['Проверки', 'Проверки и споры', '.mx-case'],
    ['Первая работа', 'Первая работа', '.fa-timeline'],
    ['Доступ к рынку', 'Доступ к рынку', '.fa-funnel'],
    ['Доверие', 'Лаборатория доверия', '.fa-run-form'],
    ['Сценарии риска', 'Сценарии риска', '.fa-people'],
    ['Сравнение правил', 'Сравнение правил', '.fa-bars'],
    ['Очередь допуска', 'Очередь допуска', '.al-grid'],
    ['Готовность GPU', 'Готовность GPU', '.al-probe'],
    ['Владельцы', 'Владельцы', '.al-map'],
    ['Риск заказчика', 'Риск заказчика', '.al-waterfall'],
    ['Серии опытов', 'Серии опытов', '.al-run'],
    ['Лаборатория', 'Лаборатория экономики', '.mx-compare-row'],
  ]
  await page.goto(base)
  await page.locator('.nl-topology').waitFor()
  for (const width of [1440, 320, 390, 768, 1024]) {
    await page.setViewportSize({ width, height: 850 })
    for (const theme of ['dark', 'light']) {
      await click(theme === 'dark' ? 'Тёмная тема' : 'Светлая тема')
      for (const [name, header, selector] of cases) {
        const mobile = await page.locator('.sr-menu').isVisible()
        if (mobile) await click('Открыть меню')
        const menu = page.locator(mobile ? 'dialog .sr-nav' : '.sr-side .sr-nav')
        await menu.getByRole('link', { name, exact: true }).click()
        await page.getByRole('heading', { name: header, exact: true, level: 1 }).waitFor()
        await page
          .locator(selector + ':visible')
          .first()
          .waitFor()
        const state = await page.evaluate(async () => {
          await document.fonts.ready
          return {
            theme: document.documentElement.dataset.theme,
            width: document.documentElement.scrollWidth,
            overs: [...document.querySelectorAll('main button,main a,main select,main input')]
              .filter((e) => e.offsetHeight && e.getBoundingClientRect().right > innerWidth + 1)
              .map((e) => e.textContent.slice(0, 30)),
          }
        })
        check(
          state.theme === theme && state.width <= width && !state.overs.length,
          name + ' ' + width + ' ' + JSON.stringify(state),
        )
      }
    }
  }
  await page.setViewportSize({ width: 390, height: 844 })
  await page.getByRole('button', { name: /Все параметры/ }).click()
  const box = page.getByRole('dialog')
  const visibleActions = async () =>
    box.locator('footer').evaluate((e) => {
      const b = e.getBoundingClientRect()
      return b.top > 0 && b.bottom <= innerHeight
    })
  check(await visibleActions(), 'Lab action below the visible area')
  await box.getByRole('button', { name: 'Применить параметры' }).click()
  await click('Сравнить стратегии')
  await page.locator('.mx-result-name').filter({ hasText: 'Опыт №1' }).waitFor()
  const presets = page.getByLabel('Сценарий опыта')
  for (let i = 1; i <= 10; i++) {
    await presets.selectOption({ index: i })
    await click('Сравнить стратегии')
    if (i === 10) {
      await page.getByRole('button', { name: /Идёт расчёт/ }).waitFor()
      check(
        (await presets.isDisabled()) && (await page.getByLabel('История опытов').isDisabled()),
        'A comparison may not erase edits in flight',
      )
      check(
        await page.getByRole('button', { name: /Все параметры/ }).isDisabled(),
        'Parameter editor must wait',
      )
    }
    const title = page.locator('.mx-result-name').filter({ hasText: 'Опыт №' + (i + 1) + ' ·' })
    await title.waitFor({ timeout: 90000 })
    if (i === 10)
      check(
        (await title.textContent()).includes('Контроль'),
        'Control title must match the selected scenario',
      )
    check(!(await page.getByText(/Условия изменились/).isVisible()), 'Wrong comparison inputs')
    check((await page.locator('.mx-bars .nl-bar').count()) === 3, 'Missing strategy')
  }
  const results = await page.evaluate(async () => await (await fetch('/api/network/studies')).json())
  check(new Set(results.map((r) => r.study.preset)).size === 10 && results.length === 11, 'Missing presets')
  check(
    results[0].rows.every((row) => row.frames === 100000 && row.reserved === 0),
    'Wrong control totals',
  )
  await click('Открыть меню')
  await page.locator('dialog .sr-nav').getByRole('link', { name: 'Рынок', exact: true }).click()
  await click('Создать заказ')
  await box.getByLabel('Стратегия отбора').selectOption('value')
  await box.getByText('Ставка фиксируется', { exact: false }).waitFor()
  check(await box.evaluate((d) => d.scrollWidth <= d.clientWidth + 1), 'Narrow order dialog')
  check(await visibleActions(), 'Order action below the visible area')
  await box.getByLabel('Аренда кадра').fill('')
  await box.getByText('Заполните поля заказа для оценки.').waitFor()
  await box.getByLabel('Аренда кадра').fill('30')
  await box.getByText('Ставка фиксируется', { exact: false }).waitFor()
  await page.keyboard.press('Escape')
  for (const role of ['web', 'desktop', 'operator']) {
    await page.setViewportSize({ width: 1360, height: 880 })
    await page.goto(base + role + '?standalone=1')
    await page.locator('.nav-item').first().waitFor()
    check((await page.locator('.sim-run').count()) === 0, role + ' standalone')
    const popup = page.waitForEvent('popup')
    await page.getByRole('link', { name: 'Симулятор', exact: true }).click()
    const shared = await popup
    if (role === 'web') {
      await shared.locator('.rw-shell[data-run]').waitFor()
      await shared.getByRole('heading', {name:'Обзор сети',exact:true}).waitFor()
      await shared.getByRole('button',{name:'Подключить Desktop',exact:true}).waitFor()
    } else await shared.locator('.sim-run[data-run]').waitFor()
    await shared.close()
  }
  // Seed the isolated server through its command API. The browser then drives the transitions.
  const startCases = async (mode) =>
    page.evaluate(async (mode) => {
      let state = await (await fetch('/api/network/state')).json()
      const send = async (action) => {
        const { workspace, run, version } = state
        const response = await fetch('/api/network/commands', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({
            workspace,
            run,
            version,
            role: 'simulator',
            requestId: crypto.randomUUID(),
            action,
          }),
        })
        if (!response.ok) throw new Error(await response.text())
        state = await response.json()
      }
      const plan = state.net.plan
      Object.assign(plan, {
        scenario: 'normal',
        nodes: 11,
        customers: 1,
        support: 0,
        orders: 1,
        maxRate: 180000,
        reviewPct: 100,
      })
      if (mode === 'classic') plan.market = null
      else Object.assign(plan.market, { invalid: 100, unstable: 0, novices: 0 })
      await send({ type: 'run', plan, play: false })
      if (mode === 'cancel') await send({ type: 'edit', edit: { type: 'cancel', job: 1 } })
      else for (let t = 0; t < 6; t++) await send({ type: 'step' })
      return state.net.nodes.find((n) => n.access.firstLease)?.id
    }, mode)
  // A cancellation at time zero still has a reservation and a complete frame history.
  await startCases('cancel')
  await page.goto(base + '#/auction/1/57')
  await page.getByText('Кадр без назначения', { exact: true }).first().waitFor()
  await click('Кадр в заказе')
  await page.locator('dialog .nl-frame[aria-pressed="true"]').filter({ hasText: /^57$/ }).waitFor()
  await page.keyboard.press('Escape')
  // Closing the last dispute on page two must reveal the ten remaining disputes.
  await startCases('disputes')
  await page.goto(base + '#/checks')
  await click('Открытые споры')
  await page.getByText('1–10 из 11', { exact: true }).waitFor()
  await click('Следующая страница')
  await page.getByText('11–11 из 11', { exact: true }).waitFor()
  await click('Имитировать тайм-аут')
  await page.getByRole('dialog').getByRole('button', { name: 'Имитировать тайм-аут' }).click()
  await page.locator('.mx-case').getByText('Нет решения', { exact: true }).first().waitFor()
  await page.locator('button.mx-check').nth(9).waitFor()
  check((await page.getByLabel('Статус проверки').inputValue()) === 'active', 'Lost dispute filter')
  const leased = await startCases('classic')
  check(leased, 'Classic queue did not issue a frame')
  await page.goto(base + '#/first/' + leased)
  const admission = page.locator('.fa-timeline li').nth(1)
  await admission.locator('a').waitFor()
  check((await admission.textContent()).includes('Допуск подтверждён арендой'), 'Missing classic admission')
  check(!errors.length, errors.slice(0, 4).join('\n'))
  return 'MARKET_VIEWS_UI_OK'
}
