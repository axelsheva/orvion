import { useState } from 'react'
import { CheckIcon, DownloadSimpleIcon } from '@phosphor-icons/react'
import { Card, Badge, LinkTo } from '../Workspace.jsx'
import { Rows, saveFile } from '../Details.jsx'
import { native } from '../session.jsx'
import { cash } from './model.js'
import {
  costRows,
  durations,
  intentName,
  models,
  modes,
  passRows,
  rateRows,
  runById,
  runId,
  samples,
  stage,
} from './inference.js'
import './storage-network.css'

function Input({ choices, label, value, choose, disabled }) {
  return (
    <label>
      {label}
      <select value={value} onChange={(e) => choose(e.target.value)} disabled={disabled}>
        <option value="">Выберите вариант</option>
        {Object.entries(choices).map(([key, title]) => (
          <option value={key} key={key}>
            {title}
          </option>
        ))}
      </select>
    </label>
  )
}

export function InferenceRequest({ panel, p, origin }) {
  const { state: s, busy, send } = panel
  const { ticket } = p
  const q = p.edit.run
  const { terms, order, amount } = q
  const launch = terms.kind === 'launch'
  const collect = terms.kind === 'collect'
  const v = s.data.inference
  const o = runById(v.orders, order)
  const wallet = s.data.account
  const trial = s.inferenceTrial
  const [entry, set] = useState({ sample: '', mode: '' })
  const [skip, omit] = useState(false)
  const [verified, verify] = useState(false)
  const choice = trial?.choice || entry
  const ready = !!choice.sample && !!choice.mode
  const permitted = !launch || (ready && (trial ? trial.valid : skip) && amount <= wallet.available)
  const confirm = () => {
    if (verified && permitted)
      send({
        type: 'decide',
        accept: true,
        ticket,
        ...(launch ? { consent: { choice, confirmed: true, skipTrial: !trial && skip } } : {}),
      })
  }
  const change = (field) => (value) => {
    set({ ...entry, [field]: value })
    verify(false)
    omit(false)
  }
  return (
    <Card title={intentName[terms.kind]} extra={<Badge tone="orange">Ждёт решения</Badge>} cls="sn">
      <div className="sr-stack">
        <div>
          <strong>
            {wallet.name} · {runId(order)} · {models[launch ? terms.model : o.model].name}
          </strong>
          <p className="sr-muted">Источник · {origin}</p>
        </div>
        {launch ? (
          <>
            <div className="sn-faults">
              <Input
                choices={samples}
                label="Тестовый вход"
                value={choice.sample}
                choose={change('sample')}
                disabled={busy || !!trial}
              />
              <Input
                choices={modes}
                label="Режим данных"
                value={choice.mode}
                choose={change('mode')}
                disabled={busy || !!trial}
              />
            </div>
            <p>
              {choice.mode === 'public'
                ? 'Public · Все участники опыта могут читать вход.'
                : choice.mode === 'encrypted'
                  ? 'Encrypted · Имитация шифрования до отправки. Исполнитель и проверяющие видят вход.'
                  : 'Выберите, кому доступен вход.'}{' '}
              Web увидит номера токенов. В журнал попадут только параметры тестового примера.
            </p>
            {trial ? (
              <div className="sr-next" role={trial.valid ? 'status' : 'alert'}>
                <div>
                  <strong>{trial.valid ? 'Проба прошла · 0 ORV' : 'Проба не прошла · 0 ORV'}</strong>
                  <p>
                    {trial.valid
                      ? 'Веса читаются. Параметры пробы закреплены за этим запросом.'
                      : 'Веса не читаются. Отклоните запрос и выберите другой вход в новом черновике. Пропуск после пробы недоступен.'}
                  </p>
                </div>
              </div>
            ) : (
              <>
                <div className="sr-actions">
                  <button
                    className="btn"
                    onClick={() => send({ type: 'inferenceTrial', ticket, choice })}
                    disabled={!ready || skip || busy}
                  >
                    Провести пробу · 0 ORV
                  </button>
                </div>
                <label className="wp-check">
                  <input
                    type="checkbox"
                    checked={skip}
                    disabled={!ready || busy}
                    onChange={(e) => {
                      omit(e.target.checked)
                      verify(false)
                    }}
                  />
                  <span>
                    Пропустить пробу. Я принимаю риск оплаты работы без полезного ответа при ошибке входа.
                  </span>
                </label>
              </>
            )}
            {choice.sample === 'broken' && skip && (
              <p role="alert">
                Вход содержит нечитаемые веса. Если повтор подтвердит ошибку, кошелёк оплатит работу без
                результата.
              </p>
            )}
            <Rows
              items={[
                ['Запросы', v.count + ' × ' + v.tokens + ' токенов'],
                ...rateRows(q, v.count),
                ['Доступно', cash(wallet.available)],
                ['После резерва', cash(wallet.available - amount)],
              ]}
            />
            <details>
              <summary>
                Паспорт · {models[terms.model].name} · Seed {terms.seed}
              </summary>
              <Rows items={passRows(terms)} />
            </details>
            <Rows
              items={[
                ['Исполнители', 'Atlas 11 · При повторе Vega 03'],
                ['Проверяющий', v.verifier],
                ['Арбитры', v.arbiters.join(', ')],
                ['Комиссия', 'Сеть Orvion'],
                ...durations(v.times),
              ]}
            />
            <small>
              Сроки указаны в шагах Simulator. Сверка оплачивается даже при расхождении. Оплата работы
              возможна после срока возражения. Остаток вернётся в кошелёк.
            </small>
            {amount > wallet.available && (
              <p role="alert">Для резерва не хватает средств. Отклоните черновик.</p>
            )}
          </>
        ) : collect ? (
          <>
            <Rows
              items={[
                ['Запрос', '№' + terms.unit],
                ['Попытка', '№' + terms.attempt],
                ['Ответ', v.tokens + ' токенов · JSON'],
                ['Получатель', wallet.name],
                ['Стоимость', cash(0)],
              ]}
            />
            <p>
              Desktop сохранит доступ к ответу в журнале кошелька. Получение не меняет срок возражения и
              выплату.
            </p>
          </>
        ) : (
          <>
            <Rows items={costRows(o.totals)} />
            <p>
              {o.phase === 'disputed'
                ? 'Сначала завершите спор в Simulator или Web. Система вернёт остаток после решения. Без повторного назначения.'
                : 'После подтверждения в кошелёк вернётся ' + cash(o.totals.held) + '.'}{' '}
              Новых назначений не будет. Прежние выплаты сохранятся.
            </p>
          </>
        )}
        <label className="wp-check">
          <input
            type="checkbox"
            checked={verified}
            onChange={(e) => verify(e.target.checked)}
            disabled={busy || !permitted}
          />
          {launch
            ? 'Я сверил вход, режим, паспорт, получателей, сроки и резерв ' + cash(amount)
            : collect
              ? 'Я сверил запрос и получателя'
              : 'Я сверил возврат и условия закрытия'}
        </label>
        <div className="sr-actions">
          <button
            className="btn"
            disabled={busy}
            onClick={() => send({ type: 'decide', ticket, accept: false })}
          >
            Отклонить
          </button>
          <button className="btn primary" disabled={!permitted || !verified || busy} onClick={confirm}>
            <CheckIcon size={17} />
            {launch ? 'Подтвердить резерв' : collect ? 'Подтвердить получение' : 'Подтвердить закрытие'}
          </button>
        </div>
        {panel.error && <p role="alert">{panel.error}</p>}
      </div>
    </Card>
  )
}

export function inferenceDestination(receipt) {
  const { order, terms: t } = receipt
  const path = { launch: 'progress', collect: 'compare', close: 'billing' }[t.kind]
  return 'inference/' + path + '/' + order + (t.unit ? '?unit=' + t.unit + '&attempt=' + t.attempt : '')
}

function Result({ panel, o, u }) {
  const [error, report] = useState('')
  const [loading, wait] = useState(false)
  const download = async () => {
    wait(true)
    report('')
    try {
      const result = await panel.read({ type: 'inferenceResult', order: o.id, unit: u.id })
      if (
        result.order !== o.id ||
        result.unit !== u.id ||
        result.attempt !== u.attempts.length ||
        !Array.isArray(result.tokens)
      )
        throw new Error('Проверьте заказ повторно.')
      saveFile(
        new Blob([JSON.stringify(result, null, 2)], { type: 'application/json' }),
        'Orvion-' + runId(o.id) + '-' + u.id + '.json',
      )
    } catch (err) {
      report(err.message)
    } finally {
      wait(false)
    }
  }
  return (
    <div className="sr-actions">
      <button className="btn" onClick={download} disabled={loading || panel.busy}>
        <DownloadSimpleIcon size={17} />
        Скачать ответ №{u.id} · JSON
      </button>
      {error && <p role="alert">{error}</p>}
    </div>
  )
}

export function InferenceHistory({ v, panel, compact = false }) {
  const number = Number(location.hash.match(/^#\/wallet\/inference\/(\d+)$/)?.[1]) || 0
  const [id, select] = useState(number)
  const o = runById(v.orders, id) || v.orders.at(-1)
  if (!o) return null
  const { choice, skipTrial } = o.consent
  const received = o.units.filter((u) => u.received)
  const [title, tone] = stage(o)
  return (
    <Card
      title={compact ? 'Инференс' : 'Журнал инференса'}
      cls="sn"
      extra={<Badge tone={tone}>{title}</Badge>}
    >
      <div className="sr-stack">
        <select aria-label="Заказ инференса" value={o.id} onChange={(e) => select(+e.target.value)}>
          {[...v.orders].reverse().map((row) => (
            <option key={row.id} value={row.id}>
              {runId(row.id)} · {models[row.model].name} · Seed {row.passport.seed}
            </option>
          ))}
        </select>
        <Rows
          items={
            compact
              ? [
                  ['В резерве', cash(o.totals.held)],
                  ['Оплачено', o.paid + ' из ' + v.count],
                  ['Получено', received.length],
                ]
              : [
                  ['Вход', samples[choice.sample]],
                  ['Режим', modes[choice.mode]],
                  ['Проба', skipTrial ? 'Пропуск подтверждён' : 'Прошла'],
                  ['Полезные ответы', o.useful],
                  ['Оплачено', o.paid + ' из ' + v.count],
                  ...costRows(o.totals),
                ]
          }
        />
        {!compact && (
          <details>
            <summary>Паспорт и условия</summary>
            <Rows items={[...passRows(o.passport), ...durations(v.times)]} />
          </details>
        )}
        {!compact &&
          !!received.length &&
          (native ? (
            <p>Для выгрузки JSON откройте кошелёк Desktop в браузере.</p>
          ) : !panel.state?.linked ? (
            <p>Для выгрузки подключите Web по коду. Подтверждать получение повторно не нужно.</p>
          ) : (
            received.map((u) => <Result key={o.id + '-' + u.id} {...{ panel, o, u }} />)
          ))}
        <div className="sr-actions">
          {compact ? (
            <a className="btn" href={'#/wallet/inference/' + o.id}>
              Журнал и ответы
            </a>
          ) : (
            <LinkTo app="web" page={'inference/billing/' + o.id}>
              Расчёт в Web
            </LinkTo>
          )}
        </div>
      </div>
    </Card>
  )
}
