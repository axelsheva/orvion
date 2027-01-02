import { useEffect, useState } from 'react'
import {
  ArrowsOutSimpleIcon,
  CaretLeftIcon,
  CaretRightIcon,
  CheckCircleIcon,
  PauseIcon,
  PlayIcon,
} from '@phosphor-icons/react'
import { Btn, Empty, IconBtn, Modal, Paginator, useSession } from '../ui.jsx'
import { frameNumber } from '../../../orvion-simulator/ui/network/render/terms.js'
import { checked } from './archive.js'
import { imageSrc, Switch } from './parts.jsx'
import { route, sequence } from './domain.js'

// A preview never creates a receipt. Only the current page and visible selections are loaded.
function usePreview(o, numbers) {
  const { panel, s } = useSession()
  const [cache, set] = useState(new Map())
  const [failed, fail] = useState('')
  const [attempt, retry] = useState(0)
  const ids = [...new Set(numbers.filter(Boolean))].join(',')
  useEffect(() => {
    const wanted = ids ? ids.split(',').map(Number) : []
    const missing = wanted.filter((n) => !cache.has(n))
    fail('')
    if (!missing.length) return
    const controller = new AbortController()
    panel
      .read({ type: 'files', job: o.id, numbers: missing }, controller.signal)
      .then((response) => {
        if (controller.signal.aborted) return
        if (
          response.job !== o.id ||
          response.run !== s.run ||
          response.workspace !== s.workspace ||
          response.files.length !== missing.length ||
          response.files.some((f, i) => f.number !== missing[i] || !checked(f))
        )
          throw Error('Не удалось сверить образец.')
        const next = new Map(wanted.filter((n) => cache.has(n)).map((n) => [n, cache.get(n)]))
        for (const f of response.files) next.set(f.number, imageSrc(f.svg))
        set(next)
      })
      .catch((e) => {
        if (!controller.signal.aborted) fail(e.message)
      })
    return () => controller.abort()
  }, [ids, attempt, panel.read, o.id])
  return { cache, failed, refresh: () => retry((v) => v + 1) }
}
const perPage = 8
export function Gallery({ o, frames, seen, saveOne, busy }) {
  const { r } = useSession()
  const [filter, pick] = useState(r.tab === 'missing' ? 'missing' : 'all')
  const items = sequence(frames, seen, filter === 'missing')
  const [number, select] = useState(r.frame || items[0]?.number)
  const [mode, view] = useState('one')
  const [period, play] = useState(false)
  const [other, choose] = useState(0)
  const [large, expand] = useState(false)
  const [query, enter] = useState('')
  const [problem, message] = useState('')
  const index = Math.max(
    0,
    items.findIndex((f) => f.number === number),
  )
  const n = items[index]?.number
  const next = (diff) => select(items[(index + diff + items.length) % items.length]?.number)
  const page = Math.floor(index / perPage) + 1
  const visible = items.slice((page - 1) * perPage, page * perPage)
  const comparison = mode === 'two' && items.length > 1
  const b = comparison
    ? items.some((f) => f.number === other) && other !== n
      ? other
      : items[(index + Math.floor(items.length / 2)) % items.length].number
    : 0
  const { cache, failed, refresh } = usePreview(o, [...visible.map((f) => f.number), b])
  const loaded = cache.has(n)
  useEffect(() => {
    if (!period || !loaded || items.length < 2) return
    const id = setTimeout(() => next(1), 220)
    return () => clearTimeout(id)
  }, [period, n, loaded, items.length])
  useEffect(() => {
    if (failed || items.length < 2) play(false)
  }, [failed, items.length])
  useEffect(() => {
    if (r.frame) select(r.frame)
    pick(!r.frame && r.tab === 'missing' ? 'missing' : 'all')
    play(false)
  }, [r.frame, r.tab])
  const seek = (target) => {
    const i = Number(query) - frameNumber(o, 1) + 1
    if (!items.some((f) => f.number === i)) return message('В выборке нет этого кадра.')
    if (target === 'b' && i === n) return message('Для сравнения выберите другой номер.')
    message('')
    if (target === 'b') choose(i)
    else select(i)
    play(false)
    enter('')
  }
  const image = (num) =>
    cache.get(num) ? (
      <img alt={'Кадр ' + frameNumber(o, num)} src={cache.get(num)} />
    ) : (
      <div className="rw-placeholder">Получаем образец…</div>
    )
  const screen = (
    <div className={'rw-viewer' + (comparison ? ' compare' : '')}>
      {[n, b].filter(Boolean).map((num, i) => (
        <div key={num}>
          {image(num)}
          <span>
            {comparison ? (i ? 'B · ' : 'A · ') : ''}Кадр {frameNumber(o, num)}
          </span>
        </div>
      ))}
    </div>
  )
  const player = (
    <div className="rw-between">
      <div className="button-row">
        <IconBtn
          icon={CaretLeftIcon}
          disabled={items.length < 2}
          label="Предыдущий кадр"
          onClick={() => {
            play(false)
            next(-1)
          }}
        />
        <Btn
          icon={period ? PauseIcon : PlayIcon}
          disabled={items.length < 2 || !!failed}
          onClick={() => {
            view('one')
            play(!period)
          }}
        >
          {period ? 'Пауза' : 'Воспроизвести'}
        </Btn>
        <IconBtn
          icon={CaretRightIcon}
          disabled={items.length < 2}
          label="Следующий кадр"
          onClick={() => {
            play(false)
            next(1)
          }}
        />
      </div>
      <span className="rw-muted">
        {index + 1} из {items.length}
      </span>
      {!large && <IconBtn label="На весь экран" icon={ArrowsOutSimpleIcon} onClick={() => expand(true)} />}
    </div>
  )
  return (
    <div className="rw-stack">
      <div className="rw-between">
        <Switch
          items={{ all: 'Все', missing: 'Не получены' }}
          value={filter}
          label="Показывать файлы"
          choose={(v) => {
            pick(v)
            play(false)
            message('')
          }}
        />
        {items.length > 1 && (
          <Switch
            items={{ one: 'Просмотр', two: 'Сравнить' }}
            value={mode}
            label="Просмотр"
            choose={(v) => {
              view(v)
              play(false)
              message('')
            }}
          />
        )}
      </div>
      {n ? (
        <>
          <div className="rw-player">
            {screen}
            {player}
            <input
              type="range"
              aria-label="Позиция в последовательности"
              min={1}
              max={items.length}
              value={index + 1}
              onChange={(e) => {
                play(false)
                select(items[+e.target.value - 1].number)
              }}
            />
          </div>
          {failed && (
            <div role="alert">
              {failed} <Btn onClick={refresh}>Повторить</Btn>
            </div>
          )}
          <div className="rw-strip">
            {visible.map((f) => (
              <button
                key={f.number}
                className={b === f.number ? 'other' : ''}
                aria-pressed={n === f.number}
                aria-label={'Показать кадр ' + frameNumber(o, f.number)}
                onClick={() => {
                  select(f.number)
                  play(false)
                }}
              >
                {image(f.number)}
                <span>{frameNumber(o, f.number)}</span>
                {seen.has(f.number) && <CheckCircleIcon size={16} weight="fill" />}
              </button>
            ))}
          </div>
          {items.length > perPage && (
            <Paginator
              total={items.length}
              limit={perPage}
              page={page}
              setPage={(v) => {
                play(false)
                select(items[(v - 1) * perPage].number)
              }}
              unit="кадров"
            />
          )}
          <div className="rw-between">
            <form
              className="button-row"
              onSubmit={(e) => {
                e.preventDefault()
                seek('a')
              }}
            >
              <input
                className="rw-input rw-jump"
                inputMode="numeric"
                aria-label="Кадр для просмотра"
                placeholder="№ кадра"
                value={query}
                onChange={(e) => {
                  message('')
                  enter(e.target.value)
                }}
              />
              <Btn type="submit" disabled={!query}>
                {comparison ? 'Показать A' : 'Показать'}
              </Btn>
              {comparison && (
                <Btn disabled={!query} onClick={() => seek('b')}>
                  Показать B
                </Btn>
              )}
            </form>
            <Btn disabled={busy} onClick={() => saveOne(n)}>
              Скачать кадр {frameNumber(o, n)}
            </Btn>
          </div>
          {problem && <p role="alert">{problem}</p>}
          <a className="rw-link" href={route('job', o.id, { frame: n })}>
            К попыткам кадра {frameNumber(o, n)}
          </a>
          {large && (
            <Modal
              className="rw-wide"
              title={'Кадр ' + frameNumber(o, n)}
              close={() => {
                expand(false)
                play(false)
              }}
            >
              {screen}
              {player}
            </Modal>
          )}
        </>
      ) : (
        <Empty
          title="Все доступные файлы получены"
          action={<Btn onClick={() => pick('all')}>К галерее</Btn>}
        />
      )}
    </div>
  )
}
