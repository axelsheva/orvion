async (page) => {
  const origin = new URL(page.url()).origin
  const errors = []
  const check = (ok, message) => {
    if (!ok) throw Error(message)
  }
  const observe = (p) => {
    p.on('pageerror', (e) => errors.push(e.message))
    p.setDefaultTimeout(14000)
    return p
  }
  observe(page)
  const by = (p, role, name) => p.getByRole(role, { name, exact: true })
  const see = (text, p = page) => p.getByText(text, { exact: true }).first().waitFor()
  const click = (name, p = page) => by(p, 'button', name).click()
  const main = page.locator('main')
  const dialog = page.getByRole('dialog')
  const hidden = (name, p = page) => p.getByText(name, { exact: true }).first().waitFor({ state: 'hidden' })
  const popup = async (label, area = main) => {
    const opening = page.waitForEvent('popup')
    await by(area, 'link', label).click()
    return observe(await opening)
  }
  const state = async () => (await page.request.get(origin + '/api/network/state')).json()
  const snapshot = async () => (await state()).inference.orders.at(-1)
  const nav = async (name) => {
    const mobile = await by(page, 'button', 'Открыть меню').isVisible()
    if (mobile) await click('Открыть меню')
    const menu = mobile ? dialog : page.locator('aside')
    const link =
      name === 'Запуски' ? menu.getByRole('link', { name: /^Запуски( \d+)?$/ }) : by(menu, 'link', name)
    await link.focus()
    await page.keyboard.press('Enter')
    await main.getByRole('heading', { name, level: 1, exact: true }).waitFor()
  }
  const resize = (p, width) => p.setViewportSize({ width, height: width <= 390 ? 844 : 960 })
  const capture = async (p, name, width = 1440) => {
    await resize(p, width)
    const issues = await p.evaluate(async () => {
      if (
        navigator.language !== 'ru-RU' ||
        Intl.DateTimeFormat().resolvedOptions().timeZone !== 'UTC' ||
        !matchMedia('(prefers-reduced-motion: reduce)').matches
      )
        return ['browser context']
      await document.fonts.ready
      window.scrollTo(0, 0)
      await new Promise(requestAnimationFrame)
      const bad = []
      if (document.documentElement.scrollWidth > innerWidth + 1) bad.push('document')
      for (const e of document.querySelectorAll(
        'main button,main a,main .badge,main select,main .panel,main .sr-card,main .sr-badge,main .sw-file,main .sw-drive,main .metric,dialog button',
      )) {
        if (!e.offsetHeight) continue
        const b = e.getBoundingClientRect()
        if (
          (e.matches('.iw-ribbon button') && (b.width < 24 || b.height < 24)) ||
          b.left < -1 ||
          b.right > innerWidth + 1 ||
          (e.matches('button,a,.badge,.sw-file,.sw-drive,.sr-badge') && e.scrollWidth > e.clientWidth + 3)
        ) {
          bad.push((e.innerText || e.getAttribute('aria-label') || e.className).slice(0, 90))
        }
      }
      return bad
    })
    check(!issues.length, name + ' ' + width + ' clipped ' + JSON.stringify(issues))
    await p.screenshot({
      path: name + '-' + width + '.png',
      fullPage: [390, 1440].includes(width) && !(await p.getByRole('dialog').count()),
      animations: 'disabled',
    })
  }
  const gallery = async (name) => {
    for (const theme of ['light', 'dark']) {
      if (theme === 'dark') await click('Тёмная тема')
      const [label, heading] = {
        new: ['К запускам', 'Запуски'],
        runs: ['Ход выполнения', 'Ход выполнения'],
        progress: ['Сверка', 'Сверка результата'],
        compare: ['Расчёт', 'Расчёт и споры'],
        settlement: ['Ход выполнения', 'Ход выполнения'],
      }[name]
      for (const w of [320, 390, 768, 1024, 1440]) {
        if (name === 'compare') await see('461', main)
        if (name === 'new')
          await main
            .getByText(/10,00 ORV/)
            .first()
            .waitFor()
        await capture(page, 'inference-' + name + '-' + theme, w)
        if (name === 'settlement') {
          const entries = main.getByRole('link', { name: /Работа.*Проверка.*Спор.*Комиссия.*Всего/ })
          check((await entries.count()) === 10, 'Missing cost labels at ' + w)
        }
        if (name === 'progress' && w <= 768) {
          const summary = main.locator('.iw-current summary')
          await summary.focus()
          await page.keyboard.press('Tab')
          check(
            await main
              .locator('.iw-unit')
              .first()
              .evaluate((el) => document.activeElement === el),
            'Forward focus ' + w,
          )
          await page.keyboard.press('Shift+Tab')
          check(await summary.evaluate((el) => document.activeElement === el), 'Reverse focus ' + w)
          await page.keyboard.press('Tab')
          await page.keyboard.press('Enter')
          await see('Запрос №01', main)
          check(
            await main.locator('.iw-current').evaluate((el) => document.activeElement === el),
            'Selected request focus',
          )
          await page.goBack()
          await see('Запрос №10', main)
        }
        const address = page.url()
        const title = await main.getByRole('heading', { level: 1 }).innerText()
        const link = by(main, 'link', label)
        await link.focus()
        await page.keyboard.press('Enter')
        await main.getByRole('heading', { name: heading, level: 1, exact: true }).waitFor()
        await page.goBack()
        await main.getByRole('heading', { name: title, level: 1, exact: true }).waitFor()
        check(page.url() === address, 'Lost address ' + name + ' ' + w)
      }
    }
    await click('Светлая тема')
  }
  await resize(page, 1440)
  await page.goto(origin + '/web#/inference')
  await see('Найдите один неверный токен из 512')
  await capture(page, 'inference-public')
  const before = (await state()).net.customers[0].available
  const connect = by(main, 'button', 'Подключить Desktop')
  await connect.focus()
  await page.keyboard.press('Enter')
  await dialog.getByText(/распределяют резерв и могут закрыть выдачу/).waitFor()
  await capture(page, 'inference-web-permissions', 390)
  await resize(page, 1440)
  const desk = await popup('Открыть Desktop', dialog)
  await desk.getByText(/распределяют резерв и могут закрыть выдачу/).waitFor()
  await capture(desk, 'inference-desktop-permissions')
  await click('Получить код', desk)
  const code = await desk.getByLabel('Код связи').innerText()
  await page.bringToFront()
  await dialog.getByLabel('Одноразовый код').fill(code)
  await click('Подключить', dialog)
  await page.getByText(/В этой студии пока нет запусков/).waitFor()
  const follow = (label, root = main) => by(root, 'link', label).click()
  const accept = async (label = 'Подтвердить резерв') => {
    await desk.bringToFront()
    const button = by(desk, 'button', label)
    await button.waitFor()
    check(await button.isDisabled(), 'Confirmation before consent')
    await desk.getByRole('checkbox', { name: /Я сверил/ }).check()
    await button.click()
    await button.waitFor({ state: 'hidden' })
    await page.bringToFront()
    await hidden('Инференс ждёт подтверждения')
  }
  const reserve = async (sample = 'brief') => {
    await click('Передать в Desktop', main)
    await see('Инференс ждёт подтверждения')
    await desk.bringToFront()
    await desk.getByLabel('Тестовый вход').selectOption(sample)
    await desk.getByLabel('Режим данных').selectOption('encrypted')
  }
  const probe = async () => click('Провести пробу · 0 ORV', desk)
  const step = async (label) => {
    const button = by(main, 'button', label)
    await button.click()
    await button.waitFor({ state: 'hidden' })
  }
  await capture(page, 'inference-empty', 390)
  await nav('Новый запуск')
  const seed = main.getByLabel('Seed', { exact: true })
  await seed.fill('0')
  check(await by(main, 'button', 'Передать в Desktop').isDisabled(), 'invalid seed')
  await seed.fill('42')
  await main.getByRole('button', { name: /Orion 13B/ }).click()
  await main
    .getByText(/15,00 ORV/)
    .first()
    .waitFor()
  await main.getByRole('button', { name: /Lyra 7B/ }).click()
  await main
    .getByText(/10,00 ORV/)
    .first()
    .waitFor()
  await gallery('new')
  await reserve()
  await probe()
  await see('Проба прошла · 0 ORV', desk)
  await desk.locator('summary').filter({ hasText: 'Паспорт' }).first().click()
  await capture(desk, 'inference-wallet-approve', 390)
  await capture(desk, 'inference-wallet-approve')
  check((await state()).net.customers[0].available === before, 'Trial charged')
  await accept()
  await see('Выполнить 9 запросов')
  check((await state()).net.customers[0].available === before - 10000000, 'Reserve')
  await step('Выполнить 9 запросов')
  check((await snapshot()).paid === 9, 'Batch')
  await gallery('progress')
  await follow('Все запуски')
  await see('Все запуски')
  await gallery('runs')
  await nav('Ход выполнения')
  await page.goBack()
  await see('Все запуски')
  await page.goForward()
  await see('Сдать ответ №10')
  await step('Сдать ответ №10')
  await step('Подтвердить доступность')
  await step('Повторить на другом узле')
  await follow('Сверить ответ №10')
  await main.getByText('Первое различие №512', { exact: true }).waitFor()
  check((await snapshot()).frozen === 910000, 'Frozen share')
  await see('461', main)
  await see('416', main)
  const position = main.getByLabel('Позиция токена')
  await position.fill('1')
  await click('Следующий токен', main)
  check((await position.inputValue()) === '2', 'Token index')
  await by(main, 'button', 'Токены 497–512 · различие №512').focus()
  await page.keyboard.press('Enter')
  check((await position.inputValue()) === '512', 'Ribbon index')
  await gallery('compare')
  await follow('К расчёту и спорам')
  await see('Спор · Запрос №10')
  await gallery('settlement')
  const operator = await popup('Доходы в Operator')
  await see('Доходы по заказу', operator)
  await see('Проверяющий уже получил оплату. Оплата работы ждёт решения по спору.', operator)
  await see('0,90 ORV', operator)
  await capture(operator, 'inference-operator', 390)
  await capture(operator, 'inference-operator')
  const lab = await popup('Проверить срок спора')
  await see('Сценарий для запроса №10', lab)
  await see('Проверяющий уже получил оплату. Оплата работы ждёт решения по спору.', lab)
  await capture(lab, 'inference-simulator', 390)
  await capture(lab, 'inference-simulator')
  await page.bringToFront()
  await step('Получить решение')
  await step('Начать попытку №2')
  await nav('Ход выполнения')
  await step('Сдать ответ №10')
  await step('Подтвердить доступность')
  await step('Повторить на другом узле')
  await nav('Сверка результата')
  await see('Совпали все токены')
  await follow('Попытка №1')
  await see('Первое различие №512')
  const selected = () => main.getByLabel('Выберите запрос').locator('option:checked').innerText()
  check((await selected()).includes('Попытка №1 · Различие №512'), 'Selector used last attempt')
  await see('Запрос №10 · Текущая попытка №2', main)
  await capture(page, 'review-first-attempt', 390)
  await resize(page, 1440)
  check(!(await by(main, 'button', 'Получить ответ №10').count()), 'Rejected result')
  await follow('Попытка №2')
  await see('Совпали все токены')
  check((await selected()).includes('Попытка №2 · Все ID совпали'), 'Second attempt outcome')
  await capture(page, 'review-second-attempt', 390)
  await resize(page, 1440)
  await page.goBack()
  await see('Первое различие №512')
  check((await selected()).includes('Попытка №1 · Различие №512'), 'History used last attempt')
  await page.goForward()
  await see('Совпали все токены')
  await click('Получить ответ №10', main)
  await see('Инференс ждёт подтверждения')
  const request = observe(await page.context().newPage())
  await request.goto(origin + '/web#/workspace')
  await by(request.locator('main'), 'link', 'К запросу').click()
  await request.waitForURL('**/web#/inference/compare/1?unit=10&attempt=2')
  await request.close()
  await accept('Подтвердить получение')
  await see('К ответу в Desktop')
  check((await snapshot()).phase === 'accepted', 'Early payment')
  await step('Завершить срок возражения')
  await step('Провести выплату')
  const final = await snapshot()
  check(final.paid === 10 && final.totals.returned === 720000, 'Refund')
  check((await state()).net.customers[0].available === before - 9280000, 'Total charge')
  await follow('К расчёту и спорам')
  await see('0,72 ORV')
  await capture(page, 'inference-paid')
  const wallet = await popup('Кошелёк Desktop')
  await see('Журнал инференса', wallet)
  await see('9,28 ORV', wallet)
  await capture(wallet, 'inference-wallet')
  const download = wallet.waitForEvent('download')
  await click('Скачать ответ №10 · JSON', wallet)
  const saved = await download
  check(saved.suggestedFilename() === 'Orvion-I001-10.json', 'Copy name')
  await saved.saveAs('Orvion-I001-10.json')
  await operator.bringToFront()
  await see('0,99 ORV', operator)
  await see('0,80 ORV', operator)
  await page.bringToFront()
  await nav('Обзор')
  await capture(page, 'inference-overview', 320)
  await capture(page, 'inference-overview')
  await main.getByRole('link', { name: /Инференс/ }).click()
  await see('Все запуски')
  await resize(page, 390)
  await click('Связь с Desktop')
  await click('Отключить Desktop', dialog)
  await click('Отозвать доступ', dialog)
  await see('Подключить Desktop')
  check(!(await main.getByText(/I001/).count()), 'Revoked')
  check(!errors.length, 'Page errors ' + errors.join(' · '))
  return 'INFERENCE_UI_OK'
}
