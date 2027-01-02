async (page) => {
  const base = new URL(page.url()).origin
  page.setDefaultTimeout(14000)
  const by = (name, p = page, role = 'button') => p.getByRole(role, { name, exact: true })
  const click = (name, p = page) => by(name, p).click()
  const link = (name, p = page) => by(name, p, 'link').click()
  const see = (name, p = page) => p.getByText(name, { exact: true }).first().waitFor()
  const check = (ok, msg) => {
    if (!ok) throw Error(msg)
  }
  const snapshot = async (name) => {
    await page.evaluate(async () => {
      await document.fonts.ready
      window.scrollTo(0, 0)
    })
    await page.screenshot({ path: 'cloud-' + name + '.png', animations: 'disabled', fullPage: true })
  }
  await page.goto(base + '/web#/cloud')
  await page.setViewportSize({ width: 1440, height: 940 })
  await click('Подключить Desktop')
  const pop = page.waitForEvent('popup')
  const dialog = page.getByRole('dialog')
  await link('Открыть Desktop', dialog)
  const desk = await pop
  desk.setDefaultTimeout(14000)
  await click('Получить код', desk)
  const code = await desk.getByLabel('Код связи').innerText()
  await page.bringToFront()
  await dialog.getByLabel('Одноразовый код').fill(code)
  await click('Подключить', dialog)
  await link('Развернуть из YAML')
  await page.getByLabel('Ставка API за час в Simulator').first().selectOption('40000')
  await link('Рассчитать план')
  await see('137,088 ORV')
  await click('Передать в Desktop')
  const approval = async () => {
    await desk.bringToFront()
    await see('Подтвердить в Cloud', desk)
    await desk.getByRole('checkbox').check()
    await click('Подтвердить в Cloud', desk)
    await by('Подтвердить в Cloud', desk).waitFor({ state: 'hidden' })
    await page.bringToFront()
  }
  await approval()
  await click('Разместить реплики')
  await click('Проверить готовность')
  await see('До остановки · 627 ч')
  await link('Приложения')
  for (const [hour, left] of [
    [555, 72],
    [603, 24],
  ]) {
    await click('До предупреждения')
    await see('Часы Cloud · ' + hour + ' ч')
    await see('До остановки · ' + left + ' ч')
    await see('Мало средств')
  }
  await snapshot('warning')
  await click('До остановки')
  await see('Часы Cloud · 627 ч')
  await see('Том удалят в час 816')
  await see('0,024 ORV')
  await link('К выгрузке')
  await see('Только чтение')
  await snapshot('window')
  const first = page.waitForEvent('download')
  await click('Выгрузить данные')
  const downloaded = await first
  check(!(await downloaded.failure()), 'download inside window')
  await downloaded.saveAs('shop-window.json')
  check(await by('Создать снимок').isDisabled(), 'snapshot in read-only window')
  const open = page.waitForEvent('popup')
  await link('Simulator')
  const sim = await open
  await sim.getByRole('spinbutton').fill('93')
  await click('Продвинуть часы', sim)
  await page.bringToFront()
  await see('Часы Cloud · 720 ч')
  await see('Только чтение')
  await click('До предупреждения')
  await see('До удаления · 72 ч')
  await click('До предупреждения')
  await see('До удаления · 24 ч')
  await click('До удаления')
  await see('Часы Cloud · 816 ч')
  await see('Том удалён')
  check(await by('Выгрузить данные').isDisabled(), 'read after expiry')
  await snapshot('deleted')
  await link('Приложения')
  await click('Вернуть остаток')
  await click('Передать в Desktop', dialog)
  await approval()
  await see('Остаток возвращён')
  await see('0 ORV')
  return 'CLOUD_BUDGET_UI_OK'
}
