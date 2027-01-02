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
  const snapshot = async () => (await state()).storage.orders.at(-1)
  const nav = async (name) => {
    const mobile = await by(page, 'button', 'Открыть меню').isVisible()
    if (mobile) await click('Открыть меню')
    const menu = mobile ? dialog : page.locator('aside')
    const link =
      name === 'Файлы' ? menu.getByRole('link', { name: /^Файлы( \d+)?$/ }) : by(menu, 'link', name)
    await link.focus()
    await page.keyboard.press('Enter')
    await main.getByRole('heading', { name, level: 1, exact: true }).waitFor()
  }
  const resize = (p, width) => p.setViewportSize({ width, height: width <= 390 ? 844 : 960 })
  const capture = async (p, name, width = 1440) => {
    await resize(p, width)
    const issues = await p.evaluate(async () => {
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
      for (const w of [320, 390, 768, 1024, 1440]) await capture(page, 'storage-' + name + '-' + theme, w)
    }
    await click('Светлая тема')
  }
  await resize(page, 1440)
  await page.goto(origin + '/web#/storage')
  await see('Один файл, две реплики')
  await capture(page, 'storage-public')
  const before = (await state()).net.customers[0].available
  const connect = by(main, 'button', 'Подключить Desktop')
  await connect.focus()
  await page.keyboard.press('Enter')
  await dialog.getByText(/распределяют резерв и могут закрыть выдачу/).waitFor()
  await capture(page, 'storage-web-permissions', 390)
  await resize(page, 1440)
  const desk = await popup('Открыть Desktop', dialog)
  await desk.getByText(/распределяют резерв и могут закрыть выдачу/).waitFor()
  await capture(desk, 'storage-desktop-permissions')
  await click('Получить код', desk)
  const code = await desk.getByLabel('Код связи').innerText()
  await page.bringToFront()
  await dialog.getByLabel('Одноразовый код').fill(code)
  await click('Подключить', dialog)
  await see('Файлов пока нет')
  await capture(page, 'storage-empty', 390)
  const decide = async (action, shot = '', accept = true) => {
    await desk.bringToFront()
    const button = by(desk, 'button', action)
    await button.waitFor()
    check(await button.isDisabled(), 'wallet has no consent')
    if (action === 'Подтвердить резерв') {
      await desk.getByLabel('Тестовый файл').selectOption('atlas')
      await desk.getByLabel('Режим данных').selectOption('encrypted')
    }
    if (action === 'Подтвердить выдачу')
      await desk.getByLabel('Папка в Desktop').selectOption({ label: 'Восстановленные' })
    if (shot) {
      await capture(desk, shot, 390)
      await capture(desk, shot)
    }
    if (accept) await desk.getByRole('checkbox').first().check()
    await click(accept ? action : 'Отклонить', desk)
    await button.waitFor({ state: 'hidden' })
    await page.bringToFront()
    await hidden('Хранение ждёт подтверждения')
  }
  const propose = async (button) => {
    await click(button, main)
    await see('Хранение ждёт подтверждения')
  }
  await nav('Новый заказ')
  await see('0,96 ORV')
  await click('2 · Расчёт')
  await see('0,48 ORV')
  await click('4 · Сбой')
  await see('0,96 ORV')
  await gallery('new')
  await propose('Отправить в Desktop')
  await decide('Подтвердить резерв', '', false)
  check((await state()).net.customers[0].available === before, 'decline spent funds')
  await propose('Отправить в Desktop')
  await decide('Подтвердить резерв', 'storage-desktop-order')
  await by(main, 'heading', 'Реплики и проверки').waitFor()
  check((await state()).net.customers[0].available === before - 960000, 'incorrect reserve')
  await click('Осмотреть 30 частей')
  await see('Принять интервал 1')
  const cell = by(main, 'button', 'Часть 1 · Вне выборки').or(by(main, 'button', 'Часть 1 · В выборке'))
  await cell.focus()
  await page.keyboard.press('ArrowDown')
  check((await page.locator(':focus').getAttribute('aria-label')).startsWith('Часть 17 ·'), 'part keyboard')
  const parts = main.getByRole('combobox', { name: 'Номер части' })
  await resize(page, 320)
  await parts.selectOption('256')
  check(
    (await main.locator('.sw-grid [aria-pressed=true]').getAttribute('aria-label')).startsWith('Часть 256 ·'),
    'part 256 not selected',
  )
  await parts.selectOption('17')
  await gallery('replicas')
  await click('Принять интервал 1')
  await see('Интервал 2 из 4', main)
  const sim = await popup('Simulator')
  await click('Удалить реплику 1', sim)
  await see('Удалена', sim)
  await capture(sim, 'storage-simulator', 390)
  await capture(sim, 'storage-simulator')
  await page.bringToFront()
  await see('Доступно реплик · 1 из 2')
  await nav('Файлы')
  await see('Доступна 1 из 2')
  await gallery('files')
  await by(main, 'link', 'Восстановить файл').click()
  await propose('Восстановить файл')
  await decide('Подтвердить выдачу', 'storage-desktop-recovery')
  await main.locator('.sw-progress:not([aria-valuenow="0"])').waitFor()
  await click('Приостановить')
  await by(main, 'button', 'Продолжить передачу').waitFor()
  await main.locator('.sw-history').getByText('Пауза', { exact: true }).waitFor()
  const paused = (await snapshot()).attempt
  check(paused.outcome === 'reading' && paused.parts > 0 && paused.parts < 256, 'transfer never paused')
  await capture(page, 'storage-paused', 390)
  const progress = main.getByRole('progressbar', { name: 'Передано в Desktop' })
  check(await progress.evaluate((el) => el.getBoundingClientRect().bottom <= innerHeight), 'mobile progress')
  await resize(page, 1440)
  check((await snapshot()).attempt.parts === paused.parts, 'progress on pause')
  await click('Продолжить передачу')
  await see('Файл принят')
  const first = await snapshot()
  check(
    first.attempt.replica === 2 &&
      first.attempt.parts === 256 &&
      first.attempt.originalMatch &&
      first.attempt.rootMatch,
    'first file',
  )
  check(first.replicas[0].removed, 'automatic duplication')
  await capture(page, 'storage-recovered')
  await sim.bringToFront()
  await click('Испортить 1 байт', sim)
  await see('Изменён байт', sim)
  await page.bringToFront()
  await see('Изменён байт')
  await see('Реплика повреждена')
  await see('Целых реплик · 0 из 2')
  await propose('Скачать заново')
  await decide('Подтвердить выдачу')
  await see('Корень не совпал')
  await main.getByText('Предыдущая копия сохранена.', { exact: false }).first().waitFor()
  const failed = await snapshot()
  check(
    failed.attempt.parts === 256 &&
      failed.attempt.rootMatch === false &&
      failed.attempt.outcome === 'wrongRoot' &&
      failed.phase === 'active',
    'recovery rejected for wrong cause',
  )
  await gallery('recovery')
  await nav('Расходы и отмена')
  await propose('Запросить отмену')
  await decide('Подтвердить отмену')
  await click('Осмотреть 30 частей')
  await click('Открыть спор')
  await see('Ждём ответы хранителей')
  await gallery('billing')
  check((await snapshot()).held === 720000, 'early refund')
  await click('Собрать ответы')
  await see('Ответы собраны. Выдача закрыта.')
  const closed = await snapshot()
  check(
    closed.returned === 720000 && closed.earnings.join() === '120000,120000' && !closed.held,
    'wrong verdict or refund',
  )
  await see('В Desktop осталась копия из попытки 1.')
  await capture(page, 'storage-closed')
  const wallet = await popup('Журнал в Desktop')
  await see('Журнал хранения', wallet)
  await see('Попытка 1', wallet)
  const download = wallet.waitForEvent('download')
  await click('Сохранить Atlas.rgba · 256 МиБ', wallet)
  const saved = await download
  check(saved.suggestedFilename() === 'Atlas.rgba', 'wrong catalog file')
  await saved.saveAs('Atlas.rgba')
  await capture(wallet, 'storage-wallet')
  await page.bringToFront()
  await nav('Восстановление')
  check((await by(main, 'button', 'Скачать заново').count()) === 0, 'download after expiry')
  await nav('Реплики и проверки')
  const operator = await popup('Открыть Operator')
  await see('Хранение · заказы нод', operator)
  await see('Nord 04 · Реплика 1', operator)
  check((await by(operator, 'button', 'Удалить реплику 1').count()) === 0, 'operator has a fault control')
  await capture(operator, 'storage-operator')
  await capture(operator, 'storage-operator', 320)
  await page.bringToFront()
  await nav('Файлы')
  await by(main, 'link', 'Результаты Render')
    .or(main.getByRole('link', { name: /Результаты Render/ }))
    .first()
    .click()
  check(page.url().endsWith('#/workspace/results'), 'missing Render link')
  await page.goBack()
  await main.getByRole('link', { name: /Данные Cloud/ }).click()
  check(page.url().endsWith('#/cloud/data'), 'missing volume link')
  await page.goBack()
  await main.getByRole('heading', { name: 'Файлы', level: 1, exact: true }).waitFor()
  await click('Связь с Desktop')
  await click('Отключить Desktop', dialog)
  await click('Отозвать доступ', dialog)
  await see('Один файл, две реплики')
  check(!(await page.locator('body').innerText()).includes('Atlas.rgba'), 'revoke leaked previous file')
  check(!errors.length, errors.join(' · '))
  return 'STORAGE_UI_OK'
}
