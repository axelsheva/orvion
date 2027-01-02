import { useState } from 'react'
import { CheckIcon, HardDrivesIcon } from '@phosphor-icons/react'
import { Card, Badge, LinkTo } from '../Workspace.jsx'
import { Rows, saveFile } from '../Details.jsx'
import { native } from '../session.jsx'
import { cash } from './model.js'
import {
  attemptState,
  deadline,
  earned,
  fileLabel,
  orderById,
  repayment,
  stage,
  storageAction,
  storageId,
} from './storage.js'
import './storage-network.css'

// Data modes and mock folder names live for this Desktop window
// only. Only a catalog ID can enter an approved placement.
const local = new Map()

export function StorageRequest({ panel, p, origin }) {
  const { state: s, busy, send } = panel
  const [verified, verify] = useState(false)
  const [file, select] = useState('')
  const [mode, choose] = useState('')
  const [folder, save] = useState('')
  const { terms, order, amount } = p.edit.quote
  const v = s.data.storage
  const o = orderById(v.orders, order)
  const wallet = s.data.account
  const placing = terms.kind === 'place'
  const recovering = terms.kind === 'recover'
  const enough = amount <= wallet.available
  const valid = placing ? file && enough && mode === 'encrypted' : !recovering || folder
  const accept = async () => {
    if (!verified || !valid) return
    local.set(p.ticket, { mode, folder })
    const result = await send({
      type: 'decide',
      accept: true,
      ticket: p.ticket,
      ...(placing ? { file } : {}),
    })
    if (!result?.receipt && !panel.uncertain) verify(false)
  }
  return (
    <Card
      title={'Хранение · ' + storageAction[terms.kind]}
      extra={<Badge tone="orange">Ждёт решения</Badge>}
      cls="sn"
    >
      <div className="sr-stack">
        <div>
          <strong>
            {wallet.name} · {storageId(order)}
          </strong>
          <p className="sr-muted">Источник · {origin}</p>
        </div>
        {placing ? (
          <>
            <label>
              Тестовый файл
              <select
                value={file}
                onChange={(e) => {
                  select(e.target.value)
                  verify(false)
                }}
              >
                <option value="">Выберите файл</option>
                <option value="atlas">Atlas.rgba · 256 МиБ</option>
                <option value="halo">Halo.rgba · 256 МиБ</option>
              </select>
            </label>
            <label>
              Режим данных
              <select
                value={mode}
                onChange={(e) => {
                  choose(e.target.value)
                  verify(false)
                }}
              >
                <option value="">Выберите режим</option>
                <option value="encrypted">Encrypted · имитация до отправки</option>
                <option value="public">Public · открытые данные</option>
              </select>
            </label>
            {mode === 'public' && (
              <p role="alert">Открытое размещение недоступно. Для этого опыта выберите Encrypted.</p>
            )}
            <Rows
              items={[
                ['Получатели', 'Nord 04 и Vega 12'],
                ['Реплики', '2 × 256 МиБ'],
                ['Интервалы', terms.intervals],
                ['За реплику и интервал', cash(v.rate)],
                ['Доступно', cash(wallet.available)],
                ['Внести в резерв', cash(amount)],
                ['После резерва', cash(wallet.available - amount)],
              ]}
            />
            <p>
              До размещения Desktop зафиксирует хеш оригинала и корень данных. В опыте используется имитация
              кодирования без шифрования.
            </p>
            <p className="sr-muted">
              Web увидит название из каталога и размер. Режим останется в этом окне. Реальные файлы и ключи не
              нужны.
            </p>
            {!enough && <p role="alert">Для резерва не хватает средств. Отклоните запрос.</p>}
          </>
        ) : recovering ? (
          <>
            <Rows
              items={[
                ['Файл', fileLabel(o.file)],
                ['Объём', '256 МиБ'],
                ['Источник', 'Реплика ' + terms.replica + ' · ' + o.replicas[terms.replica - 1].operator],
                ['Срок выдачи', deadline(o)],
                ['Новый резерв', cash(0)],
              ]}
            />
            <label>
              Папка в Desktop
              <select
                value={folder}
                onChange={(e) => {
                  save(e.target.value)
                  verify(false)
                }}
              >
                <option value="">Выберите тестовую папку</option>
                <option>Восстановленные</option>
                <option>Проверка</option>
              </select>
            </label>
            <p>
              После подтверждения вернитесь в Web. Desktop примет файл только после двух сверок. При ошибке
              прежняя копия сохранится.
            </p>
            <p className="sr-muted">Папка условная. На диск ничего не запишется. Web не увидит выбор.</p>
          </>
        ) : (
          <>
            <Rows
              items={[
                ['Файл', fileLabel(o.file)],
                ['Последний интервал', o.interval],
                ['Уже выплачено', cash(earned(o))],
                ['В резерве', cash(o.held)],
                ['Максимум за интервал', cash(2 * v.rate)],
                ['Минимальный возврат', cash(repayment(o, v.rate))],
              ]}
            />
            <p>
              После этого интервала новые аренды не начнутся. Хранители получат плату по результатам проверки.
              Остаток вернётся после расчёта.
            </p>
            <p>Заберите файл до приёмки или до сбора ответов при споре. Дополнительного окна выдачи нет.</p>
          </>
        )}
        <label className="wp-check">
          <input type="checkbox" checked={verified} onChange={(e) => verify(e.target.checked)} />Я сверил
          адрес Web, условия и суммы
        </label>
        <div className="sr-actions">
          <button
            className="btn"
            disabled={busy}
            onClick={() => send({ type: 'decide', accept: false, ticket: p.ticket })}
          >
            Отклонить
          </button>
          <button className="btn primary" disabled={!verified || busy || !valid} onClick={accept}>
            <CheckIcon size={17} />
            {placing ? 'Подтвердить резерв' : recovering ? 'Подтвердить выдачу' : 'Подтвердить отмену'}
          </button>
        </div>
        {panel.error && <div role="alert">{panel.error}</div>}
      </div>
    </Card>
  )
}

export function storageDestination(receipt) {
  const route = { place: 'replicas', recover: 'recovery', cancel: 'billing' }[receipt.terms.kind]
  return 'storage/' + route + '/' + receipt.order
}

export function StorageHistory({ v, compact = false }) {
  const number = Number(location.hash.match(/^#\/wallet\/storage\/(\d+)$/)?.[1]) || 0
  const [id, pick] = useState(number)
  const o = orderById(v.orders, id) || v.orders.at(-1)
  if (!o) return null
  const entries = v.receipts.filter((r) => r.order === o.id)
  const localMode = local.get(entries[0].ticket)?.mode
  const copies = entries.filter((r) => r.terms.kind === 'recover')
  const folder = o.localCopy && local.get(copies[o.localCopy - 1].ticket)?.folder
  return (
    <Card
      cls="sn"
      title={compact ? 'Хранение' : 'Журнал хранения'}
      extra={<Badge tone={stage(o)[1]}>{stage(o)[0]}</Badge>}
    >
      <div className="sr-stack">
        <select aria-label="Заказ хранения" value={o.id} onChange={(e) => pick(+e.target.value)}>
          {v.orders
            .slice()
            .reverse()
            .map((f) => (
              <option key={f.id} value={f.id}>
                {storageId(f.id)} · {fileLabel(f.file)}
              </option>
            ))}
        </select>
        <Rows
          items={[
            ...(localMode ? [['Режим данных', 'Encrypted · имитация']] : []),
            ['Начальный резерв', cash(o.funded)],
            ['В резерве', cash(o.held)],
            ['Выплачено', cash(earned(o))],
            ['Возврат', cash(o.returned)],
            ...o.replicas.map((r, i) => [r.operator, cash(o.earnings[i])]),
            [
              'Локальная копия',
              o.localCopy ? 'Попытка ' + o.localCopy + (folder ? ' · ' + folder : '') : 'Пока нет',
            ],
            ...(o.attempt
              ? [['Последняя попытка', attemptState[o.attempt.outcome][0] + ' · ' + o.attempt.parts + ' МиБ']]
              : []),
          ]}
        />
        {!compact && o.localBands && <LocalFile order={o} />}
        <details key={entries[0].ticket}>
          <summary>Эталоны до размещения</summary>
          <small>Корень данных</small>
          <code>{o.reference.root}</code>
          <small>SHA-256 оригинала</small>
          <code>{o.reference.original}</code>
        </details>
        {!compact && (
          <>
            <div className="sn-journal">
              <div>
                <strong>Резерв · {storageId(o.id)}</strong>
                <span>{cash(o.funded)}</span>
              </div>
              {o.checks.map((c) => (
                <div key={c.interval}>
                  <span>
                    Интервал {c.interval}
                    {c.disputed ? ' · Спор' : ''}
                  </span>
                  <span>{c.paid ? cash(c.paid[0] + c.paid[1]) : 'Ждёт решения'}</span>
                </div>
              ))}
              {o.phase === 'closed' && (
                <div>
                  <strong>Возврат в кошелёк</strong>
                  <span>{cash(o.returned)}</span>
                </div>
              )}
            </div>
            {o.attempts.map((a) => (
              <div className="sn-row" key={a.number}>
                <span>
                  Попытка {a.number} · {o.replicas[a.replica - 1].operator}
                </span>
                <Badge tone={attemptState[a.outcome][1]}>{attemptState[a.outcome][0]}</Badge>
              </div>
            ))}
          </>
        )}
        <div className="sr-actions">
          {compact ? (
            <a className="btn" href={'#/wallet/storage/' + o.id}>
              <HardDrivesIcon size={18} />
              Журнал хранения
            </a>
          ) : (
            <LinkTo app="web" page={'storage/billing/' + o.id}>
              Расходы в Web
            </LinkTo>
          )}
        </div>
      </div>
    </Card>
  )
}

function LocalFile({ order }) {
  const [error, report] = useState('')
  const name = fileLabel(order.file)
  function download() {
    try {
      // Every solid RGBA band spans 16 rows of 8192 pixels. Each Blob
      // snapshots one band. Never fetch the replica or the catalog here.
      const buffer = new Uint32Array(8192 * 16)
      const bytes = new Uint8Array(buffer.buffer)
      const bands = order.localBands.map((pixel) => {
        bytes.set(pixel)
        buffer.fill(buffer[0])
        return new Blob([bytes])
      })
      if (bands.length !== 512) throw Error()
      saveFile(new Blob(bands, { type: 'application/octet-stream' }), name)
    } catch {
      report('Не удалось собрать файл. Проверьте память и повторите выгрузку.')
    }
  }
  return (
    <div>
      {native ? (
        <p>Для выгрузки тестовой копии откройте кошелёк Desktop в браузере.</p>
      ) : (
        <div className="sr-actions">
          <button className="btn" onClick={download}>
            Сохранить {name} · 256 МиБ
          </button>
        </div>
      )}
      <small>Принятая копия · 8192 × 8192 · RGBA. Повторная выдача из сети не нужна.</small>
      {error && <p role="alert">{error}</p>}
    </div>
  )
}
