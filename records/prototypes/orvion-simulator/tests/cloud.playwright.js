async (page) => {
  const base = new URL(page.url()).origin
  const errors = []
  const observe = (p) => {
    p.setDefaultTimeout(12000)
    p.on('pageerror', (e) => errors.push(e.message))
  }
  observe(page)
  const check = (ok, msg) => {
    if (!ok) throw Error(msg)
  }
  const by = (p, role, name) => p.getByRole(role, { name, exact: true })
  const click = (name, p = page) => by(p, 'button', name).click()
  const link = (name, p = page) => by(p, 'link', name).click()
  const see = (text, p = page) => p.getByText(text, { exact: true }).first().waitFor()
  const includes = async (p, text) => p.getByText(text, { exact: false }).first().waitFor()
  const dialog = (p = page) => p.getByRole('dialog')
  const row = (p, label) =>
    p
      .locator('dl > div')
      .filter({ has: p.getByText(label, { exact: true }) })
      .first()
      .locator('dd')
  const expectRow = async (p, label, value) =>
    row(p, label)
      .getByText(value, { exact: true })
      .or(
        p
          .locator('dl > div')
          .filter({ has: p.getByText(label, { exact: true }) })
          .locator('dd')
          .filter({ hasText: new RegExp('^' + value + '$') }),
      )
      .first()
      .waitFor()
  const popup = async (label, location = page) => {
    const opened = page.waitForEvent('popup')
    await link(label, location)
    const p = await opened
    observe(p)
    return p
  }
  const read = async () => (await page.request.get(base + '/api/network/state')).json()
  const resize = async (p, width) => p.setViewportSize({ width, height: width < 600 ? 844 : 960 })
  const capture = async (p, label, width = 1440, fullPage = false) => {
    await resize(p, width)
    await p.evaluate(async () => {
      await document.fonts.ready
      window.scrollTo(0, 0)
      await new Promise(requestAnimationFrame)
    })
    const bad = await p.evaluate(() => {
      const found = []
      if (document.documentElement.scrollWidth > innerWidth + 1) found.push('page')
      for (const e of document.querySelectorAll(
        'main button,main a,main input,main select,main .panel,main .badge,dialog button,dialog input',
      )) {
        if (!e.offsetHeight) continue
        const b = e.getBoundingClientRect()
        if (
          b.left < -1 ||
          b.right > innerWidth + 1 ||
          (e.matches('button') && e.scrollWidth > e.clientWidth + 3)
        ) {
          found.push((e.innerText || e.getAttribute('aria-label') || e.className).slice(0, 65))
        }
      }
      if (innerWidth <= 390) {
        for (const action of document.querySelectorAll('.cw-revision > .btn')) {
          if (action.offsetHeight > 55) found.push('snapshot action splits: ' + action.innerText)
        }
        for (const title of document.querySelectorAll('.cw .rw-stats .metric h3')) {
          const walker = document.createTreeWalker(title, NodeFilter.SHOW_TEXT)
          while (walker.nextNode()) {
            const node = walker.currentNode
            for (const word of node.data.matchAll(/\S+/g)) {
              const range = document.createRange()
              range.setStart(node, word.index)
              range.setEnd(node, word.index + word[0].length)
              if (range.getClientRects().length > 1) found.push('split title: ' + word[0])
            }
          }
        }
      }
      return found
    })
    check(!bad.length, label + ' ' + width + ' clipped ' + JSON.stringify(bad))
    await p.screenshot({ path: label + '-' + width + '.png', animations: 'disabled', fullPage })
  }
  const gallery = async (label) => {
    for (const theme of ['light', 'dark']) {
      if (theme === 'dark') await click('Тёмная тема')
      for (const width of [320, 390, 768, 1024, 1440])
        await capture(page, label + '-' + theme, width, width === 1440 || width === 390)
    }
    await click('Светлая тема')
  }
  const web = page.locator('main')
  await resize(page, 1440)
  await page.goto(base + '/web#/cloud')
  await see('Магазин на Orvion')
  await capture(page, 'cloud-public')
  const start = await read()
  const before = start.net.customers[0].available
  check(!start.cloud, 'expected fresh app')
  const connect = by(web, 'button', 'Подключить Desktop')
  await connect.focus()
  await page.keyboard.press('Enter')
  const desk = await popup('Открыть Desktop', dialog())
  const pair = async () => {
    await click('Получить код', desk)
    const code = await desk.getByLabel('Код связи').innerText()
    await page.bringToFront()
    await dialog().getByLabel('Одноразовый код').fill(code)
    await click('Подключить', dialog())
    await see('Приложений ещё нет')
  }
  await pair()
  const decide = async (accept = true, shot = '') => {
    await desk.bringToFront()
    await see('Подтвердить в Cloud', desk)
    check(await by(desk, 'button', 'Подтвердить в Cloud').isDisabled(), 'unchecked wallet decision')
    if (shot) await capture(desk, shot, 1440, true)
    if (accept) await desk.getByRole('checkbox').first().check()
    await click(accept ? 'Подтвердить в Cloud' : 'Отклонить', desk)
    await by(desk, 'button', 'Подтвердить в Cloud').waitFor({ state: 'hidden' })
    await page.bringToFront()
    await page.getByText('Cloud ждёт подтверждения', { exact: true }).waitFor({ state: 'hidden' })
  }
  const confirm = async (shot = '') => {
    await click('Передать в Desktop')
    await see('Cloud ждёт подтверждения')
    await decide(true, shot)
    await see('Сервисы и мониторинг')
  }
  const status = async () => (await read()).cloud
  await link('Развернуть из YAML')
  await see('Параметры приложения')
  const field = page.getByLabel('Манифест YAML')
  const example = await field.inputValue()
  await field.fill(example.replace('replicas: 3', 'replicas: 1'))
  await includes(page, 'api.replicas')
  check(!(await by(page, 'link', 'Рассчитать план').count()), 'invalid YAML can proceed')
  await click('Вернуть пример')
  const upload = async (text) =>
    page
      .locator('input[type=file]')
      .setInputFiles({ name: 'shop.yaml', mimeType: 'application/yaml', buffer: Buffer.from(text) })
  await upload(example + 'name: other\n')
  await includes(page, 'Поле повторяется')
  check((await field.inputValue()) === example, 'invalid upload replaced valid YAML')
  await upload(example.replace('port: 3000', 'port: 8080'))
  await page.getByLabel('Порт', { exact: true }).first().waitFor()
  check((await field.inputValue()).includes('port: 8080'), 'file contents')
  await click('Вернуть пример')
  await gallery('cloud-deploy')
  await link('Рассчитать план')
  await see('115,488 ORV')
  await see('4,762 ORV')
  await see('4,512 ORV')
  const funding = page.getByLabel('Зарезервировать, ORV')
  await funding.fill('4.761999')
  await includes(page, 'Недостаточно резерва')
  check(await by(page, 'button', 'Передать в Desktop').isDisabled(), 'shortfall')
  await funding.fill('5')
  await expectRow(page, 'Не хватает в резерве на 30 дней', '110,488 ORV')
  await expectRow(page, 'Запас до лимита', '4,512 ORV')
  await funding.fill('120')
  await see('115,488 ORV')
  await gallery('cloud-plan')
  await click('Передать в Desktop')
  await decide(false)
  check((await read()).net.customers[0].available === before, 'declined reserve')
  await confirm('cloud-consent')
  await see('Разместить реплики')
  check((await status()).ready === 0, 'accepted is not ready')
  check((await read()).net.customers[0].available === before - 120000000, 'exact funding')
  await capture(page, 'cloud-accepted')
  await click('Разместить реплики')
  await see('Проверить готовность')
  check(new Set((await status()).slots.map((s) => s.host)).size === 4, 'different failure domains')
  await click('Проверить готовность')
  await see('3 / 3')
  // The server committed this command but Web never received its reply.
  const endpoint = '**/api/network/panel'
  let ticks = 0
  const lose = async (route) => {
    if (route.request().postDataJSON().action?.type !== 'cloudAdvance') return route.continue()
    ticks++
    const reply = await route.fetch()
    check(reply.ok(), 'clock has to commit before the reply is lost')
    await route.abort()
  }
  await page.route(endpoint, lose)
  await click('+1 ч')
  await see('Ответ потерян')
  await click('Проверить исход')
  await see('Часы Cloud · 1 ч')
  await page.unroute(endpoint, lose)
  check(ticks === 1 && (await status()).hour === 1, 'a lost reply must not charge twice')
  await gallery('cloud-services')
  const op = await popup('Ноды в Operator')
  await see('Cloud · аренда ресурсов', op)
  await see('0,13', op)
  await see('0,024', op)
  await capture(op, 'cloud-operator', 1440, true)
  await capture(op, 'cloud-operator', 390)
  const sim = await popup('Смоделировать отказ')
  await see('Cloud · сценарий shop', sim)
  await capture(sim, 'cloud-simulator', 390)
  await capture(sim, 'cloud-simulator', 1440, true)
  const fail = async (name, db) => {
    await sim.bringToFront()
    await click('Отключить ' + name, sim)
    await page.bringToFront()
    await see('До окна k + 4')
    if (db) {
      await see('3 / 3')
      await see('База данных недоступна')
      await see('Сбой')
      await capture(page, 'cloud-db-fault')
    } else {
      await see('2 / 3')
      check((await status()).available, 'API failed despite healthy replicas')
    }
    for (const step of ['До окна k + 4', 'До окна k + 7', 'Назначить замену', 'Проверить готовность'])
      await click(step)
    await see('3 / 3')
    await see('1 / 1')
    await see('Работает')
  }
  const initial = await status()
  await fail('api-1', false)
  await fail('db-1', true)
  const after = await status()
  check(
    after.available && after.generation === 2 && after.downtime > 0 && after.loss === 0,
    'database recovery',
  )
  check(
    [0, 1].every(
      (slot) =>
        initial.slots.find((x) => x.slot === slot).host !== after.slots.find((x) => x.slot === slot).host,
    ),
    'new hosts',
  )
  await expectRow(sim, 'Поколение', '2')
  await click('Запись старого писателя', sim)
  await expectRow(sim, 'Отклонено старых записей', '1')
  await link('Данные')
  await expectRow(page, 'Отклонено старых записей', '1')
  await expectRow(page, 'Подтверждённая точка', '4200')
  await click('Создать снимок')
  await see('Снимок №1 · точка 4200')
  await gallery('cloud-data')
  await click('+1 ч')
  await expectRow(page, 'Подтверждённая точка', '7800')
  await click('Восстановить')
  await includes(dialog(), '3600')
  await page.keyboard.press('Escape')
  await expectRow(page, 'Подтверждённая точка', '7800')
  await click('Восстановить')
  await dialog().getByRole('checkbox').check()
  await click('Передать в Desktop', dialog())
  await decide(true, 'cloud-restore')
  await expectRow(page, 'Подтверждённая точка', '4200')
  await expectRow(sim, 'Поколение', '3')
  await click('Отключить шлюз 1', sim)
  await see('Сбой HTTPS-шлюза')
  await click('Выбрать шлюз 2')
  await see('HTTPS доступен')
  await see('Studio 01 · Запись версии 1')
  check((await status()).gateway === 1, 'gateway transfer')
  const download = page.waitForEvent('download')
  await click('Выгрузить данные')
  const file = await download
  check(file.suggestedFilename() === 'shop-data-4200.json', 'export filename')
  await file.saveAs('shop-data-4200.json')
  await includes(page, 'Выгружена точка 4200')
  await link('Приложения')
  await see('Мои приложения')
  await gallery('cloud-apps')
  const replay = async () => {
    const old = await read()
    await click('Повторить ревизию 1')
    await see('Ревизия уже принята')
    await see('Ревизия ' + old.cloud.revision, dialog())
    await click('Закрыть', dialog())
    const current = await read()
    check(
      JSON.stringify(current.cloud.slots) === JSON.stringify(old.cloud.slots) &&
        current.net.customers[0].available === old.net.customers[0].available,
      'replay charged or moved a lease',
    )
  }
  await replay()
  await link('Мониторинг')
  await click('Перезапустить api-2')
  await click('Перезапустить', dialog())
  await see('Проверить готовность')
  await click('Проверить готовность')
  await see('3 / 3')
  await click('Масштабировать')
  await click('Увеличить · Реплики API')
  await click('Сравнить план')
  await see('137,088 ORV')
  await confirm()
  await click('Разместить реплики')
  await click('Проверить готовность')
  await see('4 / 4')
  await link('Приложения')
  await replay()
  await link('Мониторинг')
  await click('Вернуть версию')
  await see('115,488 ORV')
  await confirm()
  await see('3 / 3')
  check((await status()).revision === 3, 'rollback must create its own revision')
  await link('Данные и доступ')
  await expectRow(page, 'Подтверждённая точка', '4200')
  // Visits by keyboard must keep the run and move focus to the main heading.
  for (const [name, path, title] of [
    ['Приложения', '', 'Приложения'],
    ['Развёртывание', '/deploy', 'Развёртывание'],
    ['План и бюджет', '/plan', 'План и бюджет'],
    ['Мониторинг', '/services', 'Сервисы и мониторинг'],
    ['Данные и доступ', '/data', 'Данные и доступ'],
  ]) {
    const entry = by(page.locator('aside .cw-nav'), 'link', name)
    await entry.focus()
    await page.keyboard.press('Enter')
    await by(web, 'heading', title).first().waitFor()
    await page.waitForFunction(() => document.activeElement === document.querySelector('main'))
    check(new URL(page.url()).hash === '#/cloud' + path, 'keyboard route ' + path)
  }
  // A failed poll hides private data until the very same run is visible again.
  const offline = (route) => route.abort()
  await page.route(endpoint, offline)
  await see('Нет связи с Simulator')
  check(!(await web.innerText()).includes('4200'), 'offline projection')
  await page.unroute(endpoint, offline)
  await page.reload()
  await expectRow(page, 'Подтверждённая точка', '4200')
  await link('Расходы и споры')
  await see('Общий кошелёк · Cloud')
  await includes(web, '119,692 ORV')
  await includes(web, '0,308 ORV')
  check(!(await web.innerText()).includes('Суммы расходятся'), 'cloud funds counted as a render difference')
  await link('К приложению')
  await see('Мои приложения')
  await op.goto(base + '/operator#/economy')
  await see('Баланс сходится', op)
  const perFrame = Math.round(start.summary.balance.paid / start.net.stats.paid)
  const cost = (perFrame / 1e6).toLocaleString('ru-RU', {
    minimumFractionDigits: 2,
    maximumFractionDigits: 6,
  })
  const average = op.getByText('Средняя цена кадра', { exact: true }).locator('..').locator('b')
  check((await average.innerText()) === cost + ' ORV', 'hosting charged to a render frame')
  await link('Кошелёк', desk.locator('main'))
  await see('Операции Cloud', desk)
  await capture(desk, 'cloud-wallet', 1440, true)
  await capture(desk, 'cloud-wallet', 390)
  // A wallet action must leave the YAML editor intact, even after a round trip via the list.
  await resize(desk, 1440)
  await desk.goto(base + '/desktop#/connection')
  await link('Развёртывание')
  const currentYaml = await field.inputValue()
  const unsent = currentYaml + '# независимый черновик\n'
  await field.fill(unsent)
  await link('Приложения')
  await click('Пополнить')
  await dialog().getByLabel('Сумма в ORV').fill('1')
  await click('Передать в Desktop', dialog())
  await see('Cloud ждёт подтверждения')
  await decide()
  await see('120,692 ORV')
  await link('Развёртывание')
  check((await field.inputValue()) === unsent, 'top-up discarded the editor')
  // Change the YAML after submission. The signed request still refers to the smaller disk.
  const four = currentYaml.replace('replicas: 3', 'replicas: 4')
  await field.fill(four)
  await link('Рассчитать план')
  await see('137,088 ORV')
  const extra = page.getByLabel('Добавить к резерву, ORV')
  await extra.fill('1')
  await expectRow(page, 'Свободно после резерва на хранение', '117,084 ORV')
  await click('Передать в Desktop')
  await see('Отправленный план')
  await link('Открыть черновик')
  const enlarged = four.replace('size_gib: 20', 'size_gib: 25')
  await field.fill(enlarged)
  await decide()
  check((await field.inputValue()) === enlarged, 'confirmation discarded subsequent changes')
  check((await status()).disk === 20, 'draft replaced the pending request')
  await link('Мониторинг')
  await click('Разместить реплики')
  await click('Проверить готовность')
  await see('4 / 4')
  await link('Развёртывание')
  await link('Рассчитать план')
  await click('Обновить план')
  check((await extra.inputValue()) === '0', 'unexpected second transfer in a newer draft')
  await see('142,56 ORV')
  await confirm()
  // A disk-only revision cannot be a rollback target. Revert the scale but keep the disk.
  await click('Вернуть версию')
  await see('120,96 ORV')
  await confirm()
  await see('3 / 3')
  const rolled = await status()
  check(
    rolled.revision === 6 && rolled.disk === 25 && rolled.desired === 4 && rolled.ready === 4,
    'rollback after disk expansion',
  )
  await click('Связь с Desktop')
  await click('Отключить Desktop', dialog())
  await click('Отозвать доступ', dialog())
  await see('Магазин на Orvion')
  check(!(await web.innerText()).includes('4200'), 'revoked data')
  await click('Новый опыт shop', sim)
  await click('Назад', dialog(sim))
  check((await read()).cloud.revision === 6, 'fresh run dismissed')
  await click('Новый опыт shop', sim)
  await click('Создать запуск', dialog(sim))
  await see('Приложение ещё не размещено', sim)
  const fresh = await read()
  check(
    !fresh.cloud && fresh.run !== start.run && fresh.history.some((h) => h.id === start.run),
    'new run + archive',
  )
  // The wallet can accept while the response to Web is still in flight.
  // Web learns about the new revision without ever seeing a pending ticket.
  await page.goto(base + '/web#/cloud')
  await see('Магазин на Orvion')
  await connect.click()
  await desk.goto(base + '/desktop#/connection')
  await pair()
  await link('Развернуть из YAML')
  const edited = (await field.inputValue()).replace('port: 3000', 'port: 8080')
  await field.fill(edited)
  await link('Рассчитать план')
  await see('115,488 ORV')
  let release
  const decision = new Promise((finish) => {
    release = finish
  })
  let proposals = 0
  const miss = async (route) => {
    if (route.request().postDataJSON().action?.type !== 'cloudPropose') return route.continue()
    proposals++
    const reply = await route.fetch()
    check(reply.ok(), 'proposal must reach the wallet')
    await decision
    await route.abort()
  }
  await page.route(endpoint, miss)
  await click('Передать в Desktop')
  try {
    await decide()
  } finally {
    release()
  }
  await see('Ответ потерян')
  await click('Проверить исход')
  await page.unroute(endpoint, miss)
  await see('Изменений нет')
  await link('Развёртывание')
  check((await field.inputValue()).includes('port: 8080'), 'lost the accepted change')
  await field.fill(edited.replace('size_gib: 20', 'size_gib: 25'))
  await link('Рассчитать план')
  await see('120,96 ORV')
  check((await extra.inputValue()) === '0', 'the missed ticket prefilled a second 120 ORV deposit')
  const once = await read()
  check(
    proposals === 1 &&
      once.cloud.revision === 1 &&
      once.net.customers[0].available === fresh.net.customers[0].available - 120000000,
    'duplicate charge after a missed ticket',
  )
  check(errors.length === 0, errors.join(' | '))
  return 'CLOUD_WORKSPACE_UI_OK'
}
