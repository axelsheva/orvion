import { useState } from 'react'
import {
  ArrowLeftIcon,
  ArrowRightIcon,
  DesktopIcon,
  GitDiffIcon,
  ShieldCheckIcon,
} from '@phosphor-icons/react'
import { Badge, Btn, Empty, IconBtn, Notice, Pairs, Select, useSession } from '../ui.jsx'
import { AppLink, Block } from '../render/parts.jsx'
import { route } from '../render/domain.js'
import { cash } from '../../../orvion-simulator/ui/network/model.js'
import { stage } from '../../../orvion-simulator/ui/network/inference.js'
import { outcome, unitId, useInferenceRead } from './parts.jsx'

export function Ribbon({ size, differences, position, choose }) {
  const Tag = choose ? 'button' : 'span'
  return (
    <div
      className="iw-ribbon"
      role={choose ? 'group' : undefined}
      aria-label={choose ? 'Блоки по 16 токенов' : undefined}
      aria-hidden={!choose}
    >
      {Array.from({ length: Math.ceil(size / 16) }, (_, i) => {
        const from = i * 16 + 1,
          end = Math.min(size, from + 15)
        const first = differences.find((d) => d >= from && d <= end)
        const active = position >= from && position <= end
        const name = 'Токены ' + from + '–' + end + (first ? ' · различие №' + first : ' · совпали')
        return (
          <Tag
            key={from}
            className={first ? 'diff' : ''}
            title={name}
            {...(choose
              ? {
                  type: 'button',
                  'aria-label': name,
                  'aria-pressed': active,
                  onClick: () => choose(first || from),
                }
              : {})}
          >
            {first ? '!' : ''}
          </Tag>
        )
      })}
    </div>
  )
}

export function TokenPairs({ rows, focus }) {
  return (
    <table className="iw-tokens">
      <thead>
        <tr>
          <th>Позиция</th>
          <th>Ответ</th>
          <th>Повтор</th>
          <th>Сверка</th>
        </tr>
      </thead>
      <tbody>
        {rows.map(([pos, left, right]) => (
          <tr
            key={pos}
            className={left !== right ? 'diff' : ''}
            aria-current={focus === pos ? 'true' : undefined}
          >
            <th scope="row">{pos}</th>
            <td>{left ?? 'нет'}</td>
            <td>{right ?? 'нет'}</td>
            <td aria-label={left === right ? 'Совпали' : 'Различие'}>{left === right ? '=' : '≠'}</td>
          </tr>
        ))}
      </tbody>
    </table>
  )
}

function Tokens({ data }) {
  const { reference, submitted, comparison: c } = data
  const size = Math.max(c.reference, c.submitted)
  const differences = Array.from({ length: size }, (_, i) => i + 1).filter(
    (n) => submitted[n - 1] !== reference[n - 1],
  )
  const [entry, set] = useState(String(c.first || 1))
  const valid = /^\d+$/.test(entry) && +entry >= 1 && +entry <= size
  const position = valid ? +entry : c.first || 1
  const choose = (n) => set(String(n))
  const start = Math.max(1, Math.min(size - 4, position - 2))
  const rows = Array.from({ length: 5 }, (_, i) => [
    i + start,
    submitted[start + i - 1],
    reference[start + i - 1],
  ])
  return (
    <div className="rw-stack">
      <div className="iw-line" aria-live="polite">
        <b>
          {c.matched} <small>/ {size}</small>
        </b>
        <Badge value={c.first ? ['Первое различие №' + c.first, 'red'] : ['Совпали все токены', 'green']} />
        {c.first && (
          <span className="iw-difference">
            {submitted[c.first - 1] ?? 'нет'} ≠ {reference[c.first - 1] ?? 'нет'}
          </span>
        )}
      </div>
      <div className="rw-between">
        <span>Ответ · {c.submitted}</span>
        <span>Повтор · {c.reference}</span>
      </div>
      {c.submitted !== c.reference && (
        <Notice tone="orange">Длины различаются. На позиции №{c.first} нет токена.</Notice>
      )}
      <div className="iw-map">
        <Ribbon {...{ size, differences, position, choose }} />
        <div className="rw-between">
          <small>32 блока по 16 токенов</small>
          <small>Различий · {differences.length}</small>
        </div>
      </div>
      {c.first && (differences.length > 1 || position !== c.first) && (
        <div className="iw-attempts">
          {differences.map((n, i) => (
            <button type="button" aria-pressed={position === n} onClick={() => choose(n)} key={n}>
              {i === 0 ? 'Первое различие · ' : ''}№{n}
            </button>
          ))}
        </div>
      )}
      <div className="rw-between">
        <strong>Номера токенов</strong>
        <div className="iw-jump">
          <IconBtn
            icon={ArrowLeftIcon}
            disabled={position === 1}
            label="Предыдущий токен"
            onClick={() => choose(position - 1)}
          />
          <input
            aria-label="Позиция токена"
            className="rw-input"
            inputMode="numeric"
            value={entry}
            onChange={(e) => set(e.target.value)}
            onBlur={() => choose(position)}
            onKeyDown={(e) => {
              if (e.key === 'Enter') choose(position)
            }}
            aria-invalid={!valid}
          />
          <IconBtn
            icon={ArrowRightIcon}
            disabled={position === size}
            label="Следующий токен"
            onClick={() => choose(position + 1)}
          />
        </div>
      </div>
      {!valid && <small role="alert">Введите позицию от 1 до {size}.</small>}
      <TokenPairs rows={rows} focus={position} />
      <p className="rw-muted">
        Критерий v1 требует одинаковой длины и совпадения каждого ID. Знак ≠ отмечает различие.
      </p>
    </div>
  )
}

function Evidence({ o, u, a }) {
  const { result, error, retry } = useInferenceRead(
    a?.comparison ? { type: 'inferenceDetail', order: o.id, unit: u.id, attempt: a.id } : null,
  )
  if (a?.invalid)
    return (
      <Notice tone="orange" title="Два журнала подтвердили ошибку входа">
        Тестовые веса не читаются. Вы пропустили пробу. У обоих узлов нет ответа. Работа подлежит оплате,
        полезных токенов нет.
      </Notice>
    )
  if (!a?.verified)
    return (
      <Empty
        icon={GitDiffIcon}
        title={a?.refused ? 'Профиль B отклонён' : 'Пока нет двух ответов'}
        action={<Btn href={route('progress', o.id, { unit: u.id })}>К ходу выполнения</Btn>}
      >
        {a?.refused
          ? 'Нужен повтор на профиле A. За несовместимую проверку плата не начислена.'
          : o.phase === 'refunded'
            ? 'Заказ закрыт до выполнения.'
            : 'После сдачи и подтверждения доступности выполните повтор на второй ноде.'}
      </Empty>
    )
  if (error)
    return (
      <Notice tone="red" action={<Btn onClick={retry}>Повторить</Btn>}>
        {error}
      </Notice>
    )
  return result ? <Tokens data={result} /> : <span role="status">Получаем номера токенов…</span>
}

function Collect({ o, u, a, disabled, propose }) {
  const { s } = useSession()
  const eligible = a && !a.invalid && ['accepted', 'payable', 'paid'].includes(a.phase)
  const { result, error, retry } = useInferenceRead(
    eligible && !u.received
      ? { type: 'inferenceQuote', terms: { kind: 'collect', order: o.id, unit: u.id, attempt: a.id } }
      : null,
  )
  if (!eligible) return null
  return (
    <Block title="Получение" extra={<DesktopIcon size={20} />}>
      <div className="rw-stack">
        {u.received ? (
          <>
            <p>Ответ сохранён в Desktop. В кошельке можно скачать JSON с номерами токенов.</p>
            <AppLink page={'wallet/inference/' + o.id + '?run=' + s.run}>К ответу в Desktop</AppLink>
          </>
        ) : (
          <>
            <p>
              Подтвердите получение в Desktop. Вы получите тестовый JSON. Получение бесплатно и не влияет на
              выплату.
            </p>
            {error && (
              <Notice tone="red" action={<Btn onClick={retry}>Повторить</Btn>}>
                {error}
              </Notice>
            )}
            <Btn icon={DesktopIcon} disabled={!result || disabled} onClick={() => propose(result)}>
              Получить ответ №{u.id}
            </Btn>
          </>
        )}
      </div>
    </Block>
  )
}

export function Compare({ v, o, disabled, propose }) {
  const { r } = useSession()
  const u = o.units[(r.unit || v.count) - 1]
  const a = u.attempts[(r.attempt || u.attempts.length) - 1]
  return (
    <>
      <div className="rw-between iw-selectors">
        <div className="button-row">
          <Select
            label="Выберите запрос"
            value={u.id}
            onChange={(e) => (location.hash = route('compare', o.id, { unit: +e.target.value }))}
          >
            {o.units.map((row) => (
              <option key={row.id} value={row.id}>
                {row === u && a && row.attempts.length > 1
                  ? unitId(row.id) + ' · Попытка №' + a.id + ' · ' + outcome(a)
                  : 'Запрос ' + unitId(row.id) + (row === u && a ? ' · ' + outcome(a) : '')}
              </option>
            ))}
          </Select>
          {u.attempts.length > 1 && (
            <div className="iw-attempts">
              {u.attempts.map((item) => (
                <a
                  key={item.id}
                  href={route('compare', o.id, { unit: u.id, attempt: item.id })}
                  aria-current={a === item ? 'true' : undefined}
                >
                  Попытка №{item.id}
                </a>
              ))}
            </div>
          )}
        </div>
        <Btn icon={ArrowRightIcon} href={route('settlement', o.id)}>
          К расчёту и спорам
        </Btn>
      </div>
      <div className="rw-split">
        <Block
          title={'Запрос ' + unitId(u.id) + (a ? ' · Попытка №' + a.id : '')}
          extra={a && <Badge value={stage(a)} />}
        >
          <Evidence key={u.id + '-' + a?.id} {...{ o, u, a }} />
        </Block>
        <div className="rw-stack">
          <Block title="Повтор без кеша" extra={<ShieldCheckIcon size={21} className="rw-blue" />}>
            <Pairs
              items={[
                ['Исполнитель', a?.executor || '—'],
                ['Профиль заказа', 'A · A100'],
                ...(a?.refused
                  ? [
                      ['Отклонён', 'Профиль B · H100'],
                      ['За отказ', cash(0)],
                    ]
                  : []),
                ['Проверяющий', a?.verified ? v.verifier : '—'],
                [
                  'Совместимость',
                  a?.verified ? 'Профиль A' : a?.refused ? 'Нужен другой узел' : 'Не проверена',
                ],
                ['Seed', o.passport.seed],
                ['Плата за проверку', cash(a?.costs.checks || 0)],
              ]}
            />
            <p className="rw-muted">
              Второй узел повторяет тот же запрос с теми же весами и токенизатором. Кеш ответов выключен.
            </p>
          </Block>
          <Collect key={u.id + '-' + a?.id} {...{ o, u, a, disabled, propose }} />
        </div>
      </div>
    </>
  )
}
