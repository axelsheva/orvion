import { useEffect, useRef, useState } from 'react'
import {
  ArrowRightIcon,
  DesktopIcon,
  DownloadSimpleIcon,
  HardDrivesIcon,
  PauseIcon,
  PlayIcon,
  ShieldCheckIcon,
  ArrowCounterClockwiseIcon,
} from '@phosphor-icons/react'
import { Badge, Btn, Notice, Pairs, Select, useSession } from '../ui.jsx'
import { route } from '../render/domain.js'
import { AppLink, Block, Switch } from '../render/parts.jsx'
import {
  attemptState,
  availability,
  condition,
  ended,
  evidence,
  fullLabel,
  reading,
  risk,
} from '../../../orvion-simulator/ui/network/storage.js'
import { CheckMark, FileHead, Horizon, StageBar, To, TransferLink } from './parts.jsx'

function PartMap({ o, vault }) {
  const [source, change] = useState('2')
  const [focus, select] = useState(1)
  const matrix = useRef()
  const replica = o.replicas[+source - 1]
  const c = o.inspection
  const cell = (n) => {
    const lost = replica.removed || replica.missing.includes(n)
    const damaged = n === vault.parts && replica.corrupt
    const chosen = !!c?.selected.includes(n)
    const label = lost ? 'Нет части' : damaged ? 'Изменён байт' : chosen ? 'В выборке' : 'Вне выборки'
    return [
      lost || damaged ? 'lost' : chosen ? 'selected' : '',
      label + ((lost || damaged) && chosen ? ' · В выборке' : ''),
    ]
  }
  const move = (e) => {
    const delta = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -16, ArrowDown: 16 }[e.key]
    if (!delta) return
    e.preventDefault()
    const n = Math.min(256, Math.max(1, focus + delta))
    select(n)
    matrix.current.children[n - 1].focus()
  }
  return (
    <Block
      title="Карта частей"
      extra={
        <Switch
          items={{ 1: 'Реплика 1', 2: 'Реплика 2' }}
          label="Карта реплики"
          value={source}
          choose={change}
        />
      }
    >
      <div className="sw-map">
        <div>
          <div
            ref={matrix}
            className="sw-grid"
            role="group"
            aria-label="256 частей. Используйте стрелки для выбора."
            onKeyDown={move}
          >
            {Array.from({ length: vault.parts }, (_, i) => {
              const n = i + 1
              const [tone, label] = cell(n)
              return (
                <button
                  key={n}
                  type="button"
                  className={tone}
                  title={n + ' · ' + label}
                  aria-label={'Часть ' + n + ' · ' + label}
                  aria-pressed={n === focus}
                  tabIndex={n === focus ? 0 : -1}
                  onClick={() => select(n)}
                  onFocus={() => select(n)}
                />
              )
            })}
          </div>
          <div className="sw-cell">
            <Select label="Номер части" value={focus} onChange={(e) => select(Number(e.target.value))}>
              {Array.from({ length: vault.parts }, (_, i) => (
                <option key={i} value={i + 1}>
                  Часть {i + 1}
                </option>
              ))}
            </Select>
            <span aria-live="polite">{cell(focus)[1]}</span>
          </div>
        </div>
        <div className="rw-stack">
          <div>
            <h3>{replica.operator}</h3>
            <small>
              {c
                ? 'Выборка интервала ' + c.interval + ' и состояние частей сейчас'
                : 'Осмотра пока нет. В каждой части 1 МиБ.'}
            </small>
          </div>
          <div className="sw-legend">
            <span>Вне выборки</span>
            <span className="selected">В выборке</span>
            <span className="lost">Потеря или порча</span>
          </div>
          {c ? (
            <Pairs
              items={[
                ['Первая высота с числом', c.height.toLocaleString('ru-RU')],
                ['Число', <code>{c.number}</code>],
                ['Ответы верны', c.correct[+source - 1] + ' из ' + c.selected.length],
              ]}
            />
          ) : (
            <p>
              При осмотре Simulator выберет {vault.sample} разных частей по первому числу последней десятой
              интервала.
            </p>
          )}
          <small>
            При потере 26 частей вероятность обнаружения в одной выборке равна{' '}
            {risk(26).toLocaleString('ru-RU', { maximumFractionDigits: 2 })} %. Полная сверка обнаружит потерю
            всегда.
          </small>
        </div>
      </div>
    </Block>
  )
}

export function Replicas({ o, vault, advance, disabled }) {
  return (
    <>
      <FileHead {...{ o, vault }} />
      <StageBar {...{ o, advance, disabled }} />
      {reading(o) && <Notice action={<TransferLink o={o} />}>Передача в Desktop ещё не закончилась.</Notice>}
      {!ended(o) && availability(o) < 2 && (
        <Notice
          tone="orange"
          title={'Доступно реплик · ' + availability(o) + ' из 2'}
          action={
            <Btn kind="primary" href={route('recovery', o.id)}>
              Восстановить файл
            </Btn>
          }
        >
          Восстановление вернёт файл в Desktop. Новая реплика в сети не появится.
        </Notice>
      )}
      <div className="cw-two">
        {o.replicas.map((r, i) => (
          <Block
            key={i}
            extra={<Badge value={condition(o, i)} />}
            title={'Реплика ' + (i + 1) + ' · ' + r.operator}
          >
            <div className="rw-stack">
              <Pairs
                items={[
                  ['Данные', r.removed ? 'Удалены' : 256 - r.missing.length + ' из 256 МиБ'],
                  ['Осмотр частей', evidence(o, i)],
                  ['Полная сверка', fullLabel(r)],
                  [
                    'Следующая полная сверка',
                    r.removed || ended(o)
                      ? '—'
                      : (r.lastFull?.interval || 0) + vault.fullEvery >
                          (o.cancelled ? o.interval : o.intervals)
                        ? 'За пределами срока'
                        : 'До интервала ' + ((r.lastFull?.interval || 0) + vault.fullEvery) + ' включительно',
                  ],
                ]}
              />
              <div className="button-row">
                <Btn
                  icon={ShieldCheckIcon}
                  disabled={disabled || ended(o) || reading(o) || r.removed}
                  onClick={() => advance('full', { replica: i + 1 })}
                >
                  Сверить реплику {i + 1}
                </Btn>
              </div>
            </div>
          </Block>
        ))}
      </div>
      <div className="rw-split">
        <PartMap {...{ o, vault }} />
        <div className="rw-stack">
          <Block title="Доступ к файлу">
            <div className="rw-stack">
              <p>Успешный осмотр подтверждает только выбранные части и пути до корня.</p>
              <p>
                По каждой реплике модель читает весь файл не реже раза за 30 интервалов. Оба хранителя могут
                использовать один диск.
              </p>
              <div className="button-row">
                <Btn icon={DownloadSimpleIcon} href={route('recovery', o.id)}>
                  {ended(o) ? 'История выдачи' : 'К восстановлению'}
                </Btn>
              </div>
              <To page="storageBilling" order={o} />
            </div>
          </Block>
          <Block title="Хранители" extra={<HardDrivesIcon size={19} className="rw-muted" />}>
            <p className="rw-muted">В Operator доступны состояние каждой ноды и её доход.</p>
            <AppLink app="operator" page={'storage/' + o.id}>
              Открыть Operator
            </AppLink>
          </Block>
        </div>
      </div>
    </>
  )
}

function Transmission({ o, paused, pause }) {
  const a = o.attempt
  const success = a?.outcome === 'accepted'
  const running = reading(o)
  const previous = !success && !!o.localCopy
  const tone = !a || running ? 'blue' : success ? 'green' : 'red'
  const source = a && o.replicas[a.replica - 1]
  const [label] = a ? attemptState[a.outcome] : ['Запросите файл']
  const detail = {
    reading: paused
      ? 'Передача на паузе. Полученные части сохранены.'
      : 'Оставьте эту страницу открытой до завершения сверки.',
    incomplete: 'Часть данных отсутствует. Desktop отклонил файл.',
    wrongRoot: 'Корень данных отличается от эталона. Desktop отклонил файл.',
    wrongOriginal: 'Хеш отличается от эталона. Desktop отклонил файл.',
    accepted: 'Desktop принял весь файл. Новая реплика в сети не появилась.',
    expired: 'Срок выдачи закончился до получения всех частей.',
  }
  return (
    <Block
      title={a ? 'Попытка ' + a.number : 'Приём в Desktop'}
      extra={<Badge color={tone}>{running && paused ? 'Пауза' : label}</Badge>}
    >
      <div className="rw-stack">
        <div className={'sw-transfer sw-' + tone}>
          <div className="rw-between">
            <div className="sw-title">
              <HardDrivesIcon size={19} weight="duotone" />
              {source?.operator || 'Реплика'}
            </div>
            <ArrowRightIcon size={16} />
            <div className="sw-title">
              <DesktopIcon size={19} weight="duotone" />
              Desktop
            </div>
          </div>
          <div
            className="sw-progress"
            role="progressbar"
            aria-label="Передано в Desktop"
            aria-valuenow={a?.parts || 0}
            aria-valuemin={0}
            aria-valuemax={256}
          >
            {Array.from({ length: 32 }, (_, i) => (
              <i key={i} className={i * 8 < (a?.parts || 0) ? 'on' : ''} />
            ))}
          </div>
          <div className="rw-between">
            <strong>{a?.parts || 0} из 256 МиБ</strong>
            <small>Без кеша</small>
          </div>
        </div>
        <div>
          <CheckMark title="Корень данных" value={a?.rootMatch} skip={a && !running} />
          <CheckMark title="Хеш оригинала" value={a?.originalMatch} skip={a && !running} />
        </div>
        <div aria-live="polite">
          {a ? (
            <Notice
              tone={tone}
              title={success ? 'Совпали оба эталона' : running ? (paused ? 'Пауза' : 'Получаем файл') : label}
            >
              {detail[a.outcome]} {previous && 'Предыдущая копия сохранена.'}
            </Notice>
          ) : (
            <p className="rw-muted">
              Desktop сверит полученный файл с эталонами, которые зафиксировал до размещения.
            </p>
          )}
        </div>
        {running && (
          <Btn icon={paused ? PlayIcon : PauseIcon} onClick={() => pause(!paused)}>
            {paused ? 'Продолжить передачу' : 'Приостановить'}
          </Btn>
        )}
        {o.localCopy && (
          <AppLink page={'wallet/storage/' + o.id}>Копия в Desktop · попытка {o.localCopy}</AppLink>
        )}
      </div>
    </Block>
  )
}

export function Recovery({ o, vault, propose, advance, disabled }) {
  const { s, panel } = useSession()
  const [selection, choose] = useState(null)
  const [paused, pause] = useState(false)
  const running = reading(o)
  const request = s.pending?.edit.quote?.terms
  const waiting = request?.kind === 'recover' && request.order === o.id
  const replica = waiting
    ? request.replica
    : running
      ? o.attempt.replica
      : selection === 2 || o.replicas[0].removed
        ? 2
        : selection || o.attempt?.replica || 1
  const source = o.replicas[replica - 1]
  const damaged = source.corrupt || source.missing.length > 0
  const blocked = disabled || paused || !!panel.error
  // Each 64 MiB step is a real input. A redraw, lost reply or second tab
  // must not reuse a previous stamp or invent progress in the browser.
  const next = useRef(advance)
  useEffect(() => {
    next.current = advance
  })
  useEffect(() => {
    if (!running || blocked) return
    const timer = setTimeout(() => next.current('read'), 550)
    return () => clearTimeout(timer)
  }, [running, blocked, vault.epoch, o.id])
  const closed = ended(o)
  return (
    <>
      <FileHead {...{ o, vault }} />
      <div className="cw-two sw-recovery">
        {o.attempt && <Transmission {...{ o, paused, pause }} />}
        <div className="rw-stack sw-choice">
          <Block
            title="Источник файла"
            extra={
              <span className="rw-muted">
                {closed ? 'Выдача закрыта' : 'Целых реплик · ' + availability(o) + ' из 2'}
              </span>
            }
          >
            <div className="rw-stack">
              <div className="sw-sources" role="group" aria-label="Источник файла">
                {o.replicas.map((r, i) => (
                  <button
                    key={i}
                    type="button"
                    className="sw-source"
                    disabled={closed || running || waiting || r.removed}
                    aria-pressed={!closed && replica === i + 1}
                    onClick={() => choose(i + 1)}
                  >
                    <span className="sw-icon">
                      <HardDrivesIcon weight="duotone" size={20} />
                    </span>
                    <span>
                      <strong>
                        Реплика {i + 1} · {r.operator}
                      </strong>
                      <small>Полная сверка · {fullLabel(r)}</small>
                    </span>
                    <Badge value={condition(o, i)} />
                  </button>
                ))}
              </div>
              {closed ? (
                <Notice>Срок выдачи закончился. История попыток сохранена.</Notice>
              ) : (
                <>
                  {running ? (
                    <p>Каждый шаг читает до 64 МиБ. При переходе на другой экран передача приостановится.</p>
                  ) : damaged ? (
                    <Notice tone="orange" title="Реплика повреждена">
                      Хранитель отвечает. Можно повторить чтение для проверки отказа.
                      {o.localCopy && ' Desktop сохранит последнюю исправную копию.'}
                    </Notice>
                  ) : (
                    <p>
                      Выберите папку в Desktop и вернитесь на этот экран. Модель прочитает все 256 частей
                      заново.
                    </p>
                  )}
                  {waiting ? (
                    <p className="rw-muted">Запрос в Desktop. Передача начнётся после подтверждения.</p>
                  ) : (
                    !running && (
                      <Btn
                        icon={o.attempt ? ArrowCounterClockwiseIcon : DownloadSimpleIcon}
                        kind="primary"
                        disabled={disabled}
                        onClick={() => {
                          pause(false)
                          propose({ kind: 'recover', order: o.id, replica })
                        }}
                      >
                        {o.attempt ? 'Скачать заново' : 'Восстановить файл'}
                      </Btn>
                    )
                  )}
                </>
              )}
              <To page="replicas" order={o}>
                Реплики и проверки
              </To>
            </div>
          </Block>
          <Horizon o={o} />
        </div>
        {!o.attempt && <Transmission {...{ o, paused, pause }} />}
      </div>
      <Block
        title="История попыток"
        extra={
          <AppLink app="simulator" page={'storage/' + o.id}>
            Открыть Simulator
          </AppLink>
        }
      >
        {!o.attempts.length && (
          <p className="rw-muted">После подтверждения здесь появятся источник, объём и решение Desktop.</p>
        )}
        {o.attempts
          .slice()
          .reverse()
          .map((a) => (
            <div key={a.number} className="sw-history">
              <strong>Попытка {a.number}</strong>
              <span>
                {o.replicas[a.replica - 1].operator} · Интервал {a.interval}
              </span>
              <span>{a.parts} МиБ</span>
              <Badge
                value={paused && a.outcome === 'reading' ? ['Пауза', 'blue'] : attemptState[a.outcome]}
              />
            </div>
          ))}
      </Block>
    </>
  )
}
