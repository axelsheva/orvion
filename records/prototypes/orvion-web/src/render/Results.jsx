import { useEffect, useRef, useState } from 'react'
import { CheckCircleIcon, DownloadSimpleIcon, FileZipIcon, PauseIcon } from '@phosphor-icons/react'
import { Btn, Empty, Notice, Pairs, useSession } from '../ui.jsx'
import { frameCount } from '../model.js'
import { jobId } from '../../../orvion-simulator/ui/network/model.js'
import { frameNumber } from '../../../orvion-simulator/ui/network/render/terms.js'
import { saveFile } from '../../../orvion-simulator/ui/Details.jsx'
import { checked, filename, zip } from './archive.js'
import { mark, plan, route } from './domain.js'
import { saveBatch, stored, useReceipts } from './store.js'
import { Block, FileStats, Head, OrderPicker } from './parts.jsx'
import { Gallery } from './Gallery.jsx'

function Collection({ o, frames }) {
  const { s, r } = useSession()
  const scope = mark(s, o)
  const receipts = useReceipts(scope)
  const { seen, corrupt, error } = receipts
  const [work, busy] = useState(false)
  const first = frameNumber(o, 1)
  const last = first + o.count - 1
  const [a, from] = useState(String(first))
  const [b, to] = useState(String(last))
  const lo = Number(a) - first + 1,
    hi = Number(b) - first + 1
  const ok = Number.isInteger(lo) && Number.isInteger(hi) && lo > 0 && hi >= lo && hi <= o.count
  const held = seen || new Set()
  const remaining = ok ? plan(frames, held, lo, hi) : []
  const expected = ok ? frames.slice(lo - 1, hi).filter((f) => f.state === 'paid').length : 0
  const count = expected - remaining.length
  const [damage, inject] = useState(false)
  const [bad, reject] = useState([])
  const [notice, say] = useState('')
  const [failure, fail] = useState('')
  const [paused, stop] = useState(false)
  const active = useRef()
  const controls = useRef()
  const { panel } = useSession()
  const target = remaining.includes(38 - first) ? 38 - first : remaining[0]
  const total = ok ? hi - lo + 1 : 0
  const archiveReady = ok && seen && count === total
  const failures = [...new Set([...(corrupt || []), ...bad])]
    .filter((n) => !held.has(n))
    .sort((a, b) => a - b)
  useEffect(() => () => active.current?.abort(), [])

  const run = async (kind, operation) => {
    if (active.current) return
    const controller = new AbortController()
    active.current = controller
    busy(kind)
    stop(false)
    fail('')
    say('')
    try {
      await operation(controller.signal)
    } catch (e) {
      if (controller.signal.aborted) stop(true)
      else
        fail(
          e.name === 'QuotaExceededError'
            ? 'Мало места. Освободите место в браузере и повторите.'
            : e.message || 'Не удалось получить файлы.',
        )
    } finally {
      busy(false)
      active.current = null
      await receipts.refresh()
    }
  }
  const receive = async (numbers, signal, breakAt) => {
    let invalid = []
    for (let i = 0; i < numbers.length; i += 12) {
      signal.throwIfAborted()
      const batch = numbers.slice(i, i + 12)
      const v = await panel.read({ type: 'files', job: o.id, numbers: batch }, signal)
      if (v.workspace !== s.workspace || v.run !== s.run || v.job !== o.id)
        throw Error('Запуск изменился. Обновите заказ.')
      const good = []
      for (const n of batch) {
        const matches = v.files.filter((f) => f.number === n)
        const f = matches[0]
        if (f && n === breakAt) f.svg += '!'
        if (matches.length === 1 && checked(f)) good.push(f)
        else invalid.push(n)
      }
      if (invalid.length) reject((old) => [...new Set([...old, ...invalid])])
      await saveBatch(scope, good, signal)
      receipts.commit(good)
      if (i + 12 < numbers.length) await new Promise((resolve) => setTimeout(resolve, 90))
    }
    return !invalid.length
  }
  const download = (numbers, partial = false) =>
    run('load', async (signal) => {
      const broken = damage && !partial ? target : 0
      inject(false)
      if (await receive(numbers, signal, broken)) {
        say('Получено и проверено за этот шаг · ' + frameCount(numbers.length) + '.')
      }
    })
  const saveOne = (n) =>
    run('one', async (signal) => {
      if (!held.has(n) && !(await receive([n], signal, 0))) return
      const [f] = await stored(scope, n, n)
      signal.throwIfAborted()
      if (!checked(f)) throw Error('Получите этот кадр ещё раз.')
      saveFile(new Blob([f.svg], { type: 'image/svg+xml' }), filename(frameNumber(o, n)))
      say('Кадр ' + frameNumber(o, n) + ' прошёл сверку. Файл передан браузеру.')
    })
  const pack = () =>
    run('zip', async (signal) => {
      const files = await stored(scope, lo, hi)
      signal.throwIfAborted()
      if (files.length !== total || files.some((f, i) => f.number !== lo + i))
        throw Error('В диапазоне есть пропуск. Получите недостающие кадры.')
      const archive = zip(files, first)
      saveFile(archive, jobId(o.id) + '-' + a + '-' + b + '.zip')
      say('Архив содержит ' + frameCount(total) + '. Все файлы прошли повторную сверку.')
    })
  return (
    <>
      <FileStats o={o} seen={seen} />
      {o.paid > 0 && (
        <Btn
          className="rw-download-jump"
          icon={DownloadSimpleIcon}
          onClick={() => {
            controls.current?.focus({ preventScroll: true })
            controls.current?.scrollIntoView({ block: 'start' })
          }}
        >
          К получению файлов
        </Btn>
      )}
      {!o.paid ? (
        <Block>
          <Empty title="Первый файл ещё не готов" action={<Btn href={route('job', o.id)}>К рендеру</Btn>}>
            Приёмка и оплата происходят одновременно. После оплаты здесь появится файл.
          </Empty>
        </Block>
      ) : (
        <div className="rw-split rw-results">
          <Block
            title="Последовательность"
            extra={
              <a className="rw-link" href={route('job', o.id)}>
                К заказу
              </a>
            }
          >
            {r.frame > 0 && frames[r.frame - 1]?.state !== 'paid' && (
              <Notice tone="orange">Выбранный кадр ещё недоступен. Показываем готовые файлы.</Notice>
            )}
            {seen || error ? (
              <Gallery o={o} frames={frames} seen={held} saveOne={saveOne} busy={!!work || !!error} />
            ) : (
              <p role="status">Сверяем файлы в браузере…</p>
            )}
          </Block>
          <div className="rw-stack rw-transfer" ref={controls} tabIndex={-1}>
            <Block title="Получение файлов">
              <div className="rw-stack">
                <div className="rw-fields">
                  <label className="rw-label">
                    С кадра
                    <input
                      type="number"
                      className="rw-input"
                      min={first}
                      max={last}
                      value={a}
                      disabled={!!work}
                      onChange={(e) => {
                        from(e.target.value)
                        say('')
                      }}
                    />
                  </label>
                  <label className="rw-label">
                    По кадр
                    <input
                      type="number"
                      className="rw-input"
                      min={first}
                      max={last}
                      value={b}
                      disabled={!!work}
                      onChange={(e) => {
                        to(e.target.value)
                        say('')
                      }}
                    />
                  </label>
                </div>
                {!ok ? (
                  <Notice tone="orange">
                    Выберите диапазон от {first} до {last}.
                  </Notice>
                ) : (
                  <div className="rw-progress">
                    <div className="rw-between">
                      <span>{work === 'load' ? 'Проверяем файлы' : 'В диапазоне'}</span>
                      <strong>
                        {seen ? count : '—'} / {total}
                      </strong>
                    </div>
                    <progress value={count} max={total} aria-label="Проверено в диапазоне" />
                    {expected < total && <p className="rw-muted">Ещё не готовы · {total - expected}</p>}
                  </div>
                )}
                {remaining.length > 0 && remaining.length <= 5 && count > 0 && !work && (
                  <p className="rw-muted">
                    Остались файлы · {remaining.map((n) => filename(frameNumber(o, n))).join(', ')}
                  </p>
                )}
                {error && (
                  <Notice tone="red" action={<Btn onClick={receipts.refresh}>Повторить</Btn>}>
                    {error}
                  </Notice>
                )}
                {failure && <Notice tone="red">{failure}</Notice>}
                {paused && <Notice>Пауза. Проверенные файлы остались в браузере.</Notice>}
                {failures.length > 0 && (
                  <Notice tone="red" title={'Файл не прошёл сверку · Кадр ' + frameNumber(o, failures[0])}>
                    {filename(frameNumber(o, failures[0]))}. Повторная загрузка бесплатна. Срок возражения по
                    оплаченному кадру прошёл.
                    <div>
                      <Btn disabled={!!work} onClick={() => download([failures[0]], true)}>
                        Повторить кадр {frameNumber(o, failures[0])}
                      </Btn>
                    </div>
                  </Notice>
                )}
                {notice && (
                  <p role="status" className="rw-muted">
                    {notice}
                  </p>
                )}
                {remaining.length > 0 && !work && (
                  <label className="rw-check">
                    <input type="checkbox" checked={damage} onChange={(e) => inject(e.target.checked)} />
                    <span>
                      Имитировать ошибку кадра {frameNumber(o, target)}
                      <small>Повреждение файла при передаче</small>
                    </span>
                  </label>
                )}
                {work === 'load' ? (
                  <Btn icon={PauseIcon} onClick={() => active.current?.abort()}>
                    Пауза загрузки
                  </Btn>
                ) : archiveReady ? (
                  <div className="rw-success">
                    <CheckCircleIcon size={20} weight="fill" />
                    {total === o.count ? 'Все файлы получены' : 'Диапазон получен'}
                  </div>
                ) : (
                  <Btn
                    icon={DownloadSimpleIcon}
                    kind="primary"
                    onClick={() => download(remaining)}
                    disabled={!seen || !remaining.length || !!work}
                  >
                    {remaining.length
                      ? (count || paused ? 'Докачать ' : 'Получить ') + frameCount(remaining.length)
                      : 'Ожидаем файлы'}
                  </Btn>
                )}
                <Btn
                  kind={archiveReady ? 'primary' : ''}
                  disabled={!archiveReady || !!work}
                  icon={FileZipIcon}
                  onClick={pack}
                >
                  {work === 'zip' ? 'Собираем ZIP…' : 'Скачать ZIP'}
                </Btn>
                <p className="rw-muted">
                  Web проверяет каждый файл до записи в браузере. Архив доступен после сверки всего диапазона.
                </p>
              </div>
            </Block>
            <Block title="О файлах">
              <Pairs
                items={[
                  ['Формат', 'SVG · макет'],
                  ['Разрешение', o.resolution + 'p'],
                  ['Срок выдачи', 'До конца запуска'],
                  ['Оплата за получение', '0 ORV'],
                ]}
              />
              <div className="rw-footer">
                <a className="rw-link" href={route('billing', o.id)}>
                  Сверить расходы
                </a>
              </div>
            </Block>
          </div>
        </div>
      )}
    </>
  )
}

export function Results() {
  const { s, o, r } = useSession()
  const detail = s.data.detail
  return (
    <>
      <Head title="Результаты" caption={o && jobId(o.id) + ' · ' + o.title}>
        {s.data.orders.length > 0 && <OrderPicker page="results" o={o} />}
      </Head>
      {!s.data.orders.length ? (
        <Empty title="Пока нет заказов" action={<Btn href={route('new')}>Новый заказ</Btn>} />
      ) : !detail || detail.job !== o?.id || (r.job && detail.job !== r.job) ? (
        <p role="status">Получаем список кадров…</p>
      ) : (
        <Collection key={mark(s, o)} o={o} frames={detail.frames} />
      )}
    </>
  )
}
