async page => {
  // This test only runs on the ephemeral instance created by scripts/check-ui.sh.
  const url = new URL(page.url()).origin + '/'
  await page.setViewportSize({width:1360,height:900})
  await page.goto(url + '?b101=1')
  const errors = []
  const requireTrue = (condition, message) => {
    if (!condition) throw new Error(message)
  }
  const observe = (p) => {
    p.setDefaultTimeout(6500)
    p.on('pageerror', (err) => errors.push(String(err)))
    p.on('console', (m) => {
      if (m.type() === 'error') errors.push(m.text())
    })
  }
  observe(page)
  const tabs = page.context()
  const app = async (role) => {
    const p = await tabs.newPage()
    observe(p)
    await p.goto(url + role + '?b101=1')
    return p
  }
  const button = (scope, name) => scope.getByRole('button', { name, exact: true })
  const click = (scope, name) => button(scope, name).click()
  const link = (scope, name) => scope.getByRole('link', { name, exact: true }).click()
  const dialog = (p) => p.getByRole('dialog')
  const phase = (p, value) => p.locator('[data-phase="' + value + '"]').waitFor()
  const checkText = async (p, locator, expected) => {
    const element = p.locator(locator).first()
    await element.waitFor()
    requireTrue((await element.innerText()).includes(expected), 'Missing ' + expected + ' in ' + locator)
  }
  await phase(page, 'idle')
  const web = await app('web'),
    desktop = await app('desktop'),
    operator = await app('operator')
  const all = async (value) => Promise.all([page, web, desktop, operator].map((p) => phase(p, value)))
  const reset = async () => {
    await click(page, 'Сбросить запуск')
    await click(dialog(page), 'Сбросить во всех приложениях')
    await all('idle')
  }
  const draft = async (trial = false) => {
    if (trial) await click(web, 'Запустить пробу')
    else {
      await click(web, 'Пропустить пробу')
      await click(dialog(web), 'Принимаю риск')
    }
    await web.getByRole('checkbox').check()
    await click(web, 'Отправить в Desktop')
    await all('approval')
    await checkText(desktop, '.big-balance', '248,80')
  }
  const approve = async () => {
    await click(desktop, 'Проверить запрос')
    requireTrue(await button(dialog(desktop), 'Подтвердить резерв').isDisabled(), 'Consent missing')
    await dialog(desktop).getByRole('checkbox').check()
    await click(dialog(desktop), 'Подтвердить резерв')
    await all('funded')
    await checkText(desktop, '.big-balance', '227,80')
  }
  const render = async (fail) => {
    await click(operator, 'Принять и начать рендер')
    await all('checkpoint')
    if (fail) {
      await click(operator, 'Отключить Atlas')
      await all('offline')
      await click(operator, 'Завершить аренду и передать Vega')
      await all('reassigned')
      await click(operator, 'Отправить поздний кадр № 37')
    } else await click(operator, 'Без сбоя')
    await all('review')
    await click(web, 'Проверить 100 кадров')
    await all('accepted')
  }
  const settle = async () => {
    await click(web, 'Завершить срок спора')
    await click(dialog(web), 'Завершить срок и оплатить')
  }
  const download = async (p, name, extension) => {
    const file = p.waitForEvent('download')
    await click(p, name)
    const result = await file
    requireTrue(result.suggestedFilename().endsWith(extension), 'Unexpected download')
    requireTrue(!(await result.failure()), 'Download failed')
  }
  await all('idle')
  await draft(true)
  await approve()
  await render(true)
  await click(web, 'Кадр 37 · Принят')
  await checkText(web, 'dialog', 'Vega GPU')
  await checkText(web, 'dialog', 'результат Atlas отклонён')
  await click(dialog(web), 'Закрыть')
  await download(web, 'Скачать 100 кадров', '.zip')
  await button(web, 'Скачать ZIP ещё раз').waitFor()
  await click(web, 'Оспорить кадр № 37')
  await click(dialog(web), 'Открыть спор')
  await all('disputed')
  await settle()
  await all('checking')
  await checkText(desktop, '.hero-reserve', '0,15')
  await click(web, 'Повторить проверку')
  await all('paid')
  await web.reload()
  await phase(web, 'paid')
  requireTrue((await web.locator('.sr-cell.st-paid').count()) === 100, 'Unique payments')
  await checkText(desktop, '.big-balance', '233,80')
  await link(operator, 'Начисления')
  await checkText(operator, '.sr-payment', '5,40')
  await checkText(operator, '.sr-payment + .sr-payment', '9,60')
  await download(operator, 'Выплаты · CSV', '.csv')
  await link(page, 'Журнал')
  await download(page, 'Скачать JSON', '.json')
  await link(operator, 'Обзор')
  await link(page, 'Обзор')
  await reset()
  await draft()
  await click(desktop, 'Отклонить')
  await click(dialog(desktop), 'Отклонить запрос')
  await all('declined')
  await checkText(desktop, '.big-balance', '248,80')
  await reset()
  await draft()
  await approve()
  await click(web, 'Отменить заказ')
  await click(dialog(web), 'Вернуть 21,00 ORV')
  await all('cancelled')
  await checkText(desktop, '.big-balance', '248,80')
  await reset()
  await draft()
  await approve()
  await render(false)
  await settle()
  await all('paid')
  await link(operator, 'Начисления')
  await checkText(operator, '.sr-payment', '7,50')
  await checkText(operator, '.sr-payment + .sr-payment', '7,50')
  await checkText(desktop, '.big-balance', '233,80')
  await web.setViewportSize({ width: 375, height: 810 })
  await click(web, 'Тёмная тема')
  await click(web, 'Открыть меню')
  await link(dialog(web), 'Результаты')
  await web.getByRole('heading', { name: 'Результаты', exact: true }).waitFor()
  await click(web, 'Светлая тема')
  requireTrue(errors.length === 0, errors.join('\n'))
  return 'B101_UI_OK'
}
