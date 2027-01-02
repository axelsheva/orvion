import { useState } from 'react'
import { CheckIcon, CopyIcon, GlobeHemisphereWestIcon, PlugsConnectedIcon } from '@phosphor-icons/react'
import { address, native } from '../../session.jsx'
import { Header, Card, Badge, Dialog, LinkTo } from '../../Workspace.jsx'
import { Rows } from '../../Details.jsx'
import { cash, clock, jobId } from '../model.js'
import {
  accessInfo,
  amounts,
  duration,
  frameNumber,
  outcomes,
  publicInfo,
  reasons,
  tiers,
  times,
} from './terms.js'
import { CloudTerms, CloudHistory, cloudAction } from '../CloudNetwork.jsx'
import { StorageHistory, StorageRequest, storageDestination } from '../StorageWallet.jsx'
import { InferenceRequest, InferenceHistory, inferenceDestination } from '../InferenceWallet.jsx'
import { runId, serviceReserves } from '../inference.js'
import './desktop.css'

const pageAddress = (s) => s.site || address('web', 'workspace')

export function WebAlert({ panel }) {
  if (!panel.state?.pending) return null
  return (
    <div className="sr-next">
      <span className="sr-symbol">
        <GlobeHemisphereWestIcon size={21} />
      </span>
      <div>
        <strong>Запрос из Web</strong>
        <p>Сверьте данные в кошельке до подтверждения.</p>
      </div>
      <div className="sr-actions">
        <a className="btn primary" href="#/connection">
          Проверить запрос
        </a>
      </div>
    </div>
  )
}

function Request({ panel, p }) {
  const { state: s, busy, send } = panel
  const [verified, setVerified] = useState(false)
  const o = s.data.orders.find((o) => o.id === p.job)
  const a = p.edit.offer
  if (p.edit.run) return <InferenceRequest panel={panel} p={p} origin={pageAddress(s)} />
  if (p.edit.quote) return <StorageRequest panel={panel} p={p} origin={pageAddress(s)} />
  const cloud = p.edit.approval
  const decide = (accept) => send({ type: 'decide', accept, ticket: p.ticket })
  const insufficient = (cloud?.amount ?? a?.draft.budget ?? 0) > s.data.account.available
  return (
    <Card
      title={
        cloud ? 'Cloud · ' + cloudAction[cloud.change.kind] : a ? 'Резерв для заказа' : 'Возражение по кадру'
      }
      extra={<Badge tone="orange">Ждёт решения</Badge>}
    >
      <div className="sr-stack">
        <div>
          <strong>
            {cloud ? 'shop · Ревизия ' + cloud.revision : a ? a.brief.title : o?.title + ' · ' + jobId(p.job)}
          </strong>
          <p className="sr-muted">Источник · {pageAddress(s)}</p>
        </div>
        {cloud ? (
          <CloudTerms cloud={cloud} wallet={s.data.account} current={s.data.cloud} />
        ) : a ? (
          <>
            <Rows
              items={[
                ['Заказчик', s.data.account.name],
                ['Доступно', cash(s.data.account.available)],
                ['Рендер', 'Blender ' + a.brief.blender + ' · Cycles GPU'],
                [
                  'Кадры',
                  a.brief.first +
                    '–' +
                    (a.brief.first + a.brief.count - 1) +
                    ' · ' +
                    a.brief.resolution +
                    'p · ' +
                    a.brief.vram +
                    ' ГБ',
                ],
                ['Стратегия', tiers[a.terms.strategy]],
                ['Ставка до', cash(a.draft.limit) + ' / кадр'],
                ['Прогноз', cash(a.estimate) + ' · ' + duration(a.seconds)],
                ['Бюджет', cash(a.brief.budget)],
              ]}
            />
            <Rows
              items={[
                ...amounts(a).map(([label, n]) => [label, cash(n)]),
                ['Резерв', <strong>{cash(a.draft.budget)}</strong>],
              ]}
            />
            <Rows items={times(a)} />
            <p>
              {publicInfo} {accessInfo}
            </p>
            <p className="sr-muted">
              Оплату получат исполнители принятых кадров, проверяющие и участники споров. Остаток вернётся в
              кошелёк. Сроки идут по часам Simulator.
            </p>
            {insufficient && <p role="alert">Недостаточно средств. Отклоните запрос и уменьшите сумму.</p>}
          </>
        ) : (
          <>
            <Rows
              items={[
                ['Кадр', frameNumber(o, p.frame)],
                ['Причина', reasons[p.edit.reason]],
                ['Проверка', '№' + p.edit.id],
                ['Возразить до', clock(p.due) + ' · осталось ' + duration(Math.max(0, p.due - s.time))],
                ['Из резерва на решение', cash(o.terms.panel)],
                ['Новый резерв', cash(0)],
              ]}
            />
            <p>
              Участники увидят номер кадра и причину. Модель приостановит выплату по кадру до решения. Срок
              решения спора составляет 12 секунд Simulator.
            </p>
          </>
        )}
        <label className="wp-check">
          <input type="checkbox" checked={verified} onChange={(e) => setVerified(e.target.checked)} />Я сверил
          адрес Web, условия и суммы
        </label>
        <div className="sr-actions">
          <button className="btn" disabled={busy} onClick={() => decide(false)}>
            Отклонить
          </button>
          <button
            className="btn primary"
            disabled={!verified || busy || insufficient}
            onClick={() => decide(true)}
          >
            <CheckIcon size={17} />
            {cloud ? 'Подтвердить в Cloud' : a ? 'Подтвердить резерв' : 'Подтвердить возражение'}
          </button>
        </div>
        {panel.error && <div role="alert">{panel.error}</div>}
      </div>
    </Card>
  )
}

function Code({ panel, s }) {
  const [hint, setHint] = useState('')
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(s.code)
      setHint('Код скопирован')
    } catch {
      setHint('Выделите код и скопируйте его вручную.')
    }
  }
  return (
    <Card title="Одноразовый код" extra={<Badge>2 минуты</Badge>}>
      <div className="sr-stack">
        {s.code ? (
          <>
            <div className="wp-code">
              <output aria-label="Код связи">{s.code}</output>
              {!native && (
                <button
                  className="sr-tool"
                  aria-label="Скопировать код"
                  title="Скопировать код"
                  onClick={copy}
                >
                  <CopyIcon size={20} />
                </button>
              )}
            </div>
            <p>Введите код в Web. Осталось {duration(s.codeUntil - s.now)}.</p>
            {hint && <p role="status">{hint}</p>}
          </>
        ) : (
          <p>Запросите код и введите его в окне Orvion Web. Каждый новый код заменяет предыдущий.</p>
        )}
        <div className="sr-actions">
          <button
            className={'btn ' + (s.code ? '' : 'primary')}
            disabled={panel.busy}
            onClick={() => {
              setHint('')
              panel.send({ type: 'issue' })
            }}
          >
            {s.code ? 'Новый код' : 'Получить код'}
          </button>
          <LinkTo app="web" page="workspace/connect" primary={!!s.code}>
            Перейти в Web
          </LinkTo>
        </div>
      </div>
    </Card>
  )
}

export function DesktopPanel({ panel }) {
  const { state: s, uncertain, busy, send, error, offline } = panel
  const [revoke, show] = useState(null)
  const receipt = s?.receipt
  const inferenceReceipt = s?.data?.inference?.receipts.find((rec) => rec.ticket === receipt?.ticket)
  const storageReceipt = s?.data?.storage?.receipts.find((v) => v.ticket === receipt?.ticket)
  const cloudReceipt = receipt?.ticket.endsWith('-cloud')
  return (
    <>
      <Header title="Связь с Web" subtitle="Подключение и запросы заказчика · макет Simulator 0.5">
        <a className="btn" href="#/wallet">
          Кошелёк
        </a>
      </Header>
      {offline && (
        <div className="sr-next" role="alert">
          Нет связи с Simulator.{' '}
          <button className="btn" onClick={panel.refresh}>
            Повторить
          </button>
        </div>
      )}
      {!s && !offline && <p role="status">Проверяем связь…</p>}
      {s && (
        <>
          {uncertain && (
            <div className="sr-next" role="alert">
              Ответ потерян. Сверьте исход в журнале.
              <button className="btn" onClick={panel.verify}>
                Проверить исход
              </button>
            </div>
          )}
          {error && !s.pending && (
            <div className="sr-next" role="alert">
              {error}
            </div>
          )}
          <div className="sr-split wp-grid">
            {!s.linked ? (
              <Code panel={panel} s={s} />
            ) : s.pending ? (
              <Request key={s.pending.ticket} p={s.pending} panel={panel} />
            ) : (
              <Card title="Запросы Web" extra={<Badge tone="green">На связи</Badge>}>
                <div className="sr-stack">
                  <div role="status">
                    <strong>
                      {receipt
                        ? receipt.ticket.includes('-inference-') && receipt.status === 'expired'
                          ? 'Условия инференса изменились'
                          : receipt.ticket.includes('-storage-') && receipt.status === 'expired'
                            ? 'Условия хранения изменились'
                            : cloudReceipt && receipt.status === 'expired'
                              ? 'Условия Cloud изменились'
                              : outcomes[receipt.status]
                        : 'Открытых запросов нет'}
                    </strong>
                    <p className="sr-muted">
                      {receipt?.status === 'accepted'
                        ? inferenceReceipt
                          ? runId(inferenceReceipt.order) +
                            ' · ' +
                            {
                              launch: 'Резерв подтверждён. Перейдите к ходу выполнения в Web.',
                              collect: 'Ответ получен. JSON доступен в журнале кошелька.',
                              close: 'Закрытие подтверждено. Сверьте остаток в расчёте.',
                            }[inferenceReceipt.terms.kind]
                          : storageReceipt
                            ? {
                                place: 'Резерв подтверждён. Эталоны и две реплики готовы.',
                                recover: 'Выдача разрешена. Вернитесь в Web, чтобы получить файл.',
                                cancel: 'Отмена подтверждена. Текущий интервал останется в расчёте.',
                              }[storageReceipt.terms.kind]
                            : cloudReceipt
                              ? 'Решение по shop записано. Проверьте состояние в Web.'
                              : receipt.frame
                                ? 'Спор передан на рассмотрение.'
                                : 'Заказ ' + jobId(receipt.job) + ' принят. Desktop подтвердил резерв.'
                        : 'Новый запрос появится здесь. Средства останутся в кошельке до подтверждения.'}
                    </p>
                  </div>
                  <Rows
                    items={[
                      ['Заказчик', s.data.account.name],
                      ['Доступно', cash(s.data.account.available)],
                      ['В резерве', cash(serviceReserves(s.data).total)],
                    ]}
                  />
                  <div className="sr-actions">
                    <LinkTo
                      app="web"
                      page={
                        inferenceReceipt
                          ? inferenceDestination(inferenceReceipt)
                          : receipt?.ticket.includes('-inference-')
                            ? 'inference'
                            : storageReceipt
                              ? storageDestination(storageReceipt)
                              : receipt?.ticket.includes('-storage-')
                                ? 'storage'
                                : cloudReceipt
                                  ? 'cloud/services'
                                  : 'workspace' + (receipt?.job ? '/job/' + receipt.job : '')
                      }
                    >
                      Вернуться в Web
                    </LinkTo>
                  </div>
                </div>
              </Card>
            )}
            <div className="sr-stack">
              <Card title="Доступ страницы" extra={<PlugsConnectedIcon size={22} />}>
                <div className="sr-stack">
                  <div>
                    <strong>Orvion Web 0.5</strong>
                    <p className="sr-muted">{pageAddress(s)}</p>
                  </div>
                  <p>
                    Web увидит заказы, приложения и баланс Studio 01. В Desktop вы подтверждаете резерв,
                    выдачу файла и отмену хранения. В Web вы принимаете интервалы и решаете споры. Эти
                    действия распределяют резерв и могут закрыть выдачу. В Desktop вы выбираете вход для
                    инференса, подтверждаете получение ответа и закрытие заказа. В Web видны номера токенов.
                  </p>
                  <p className="sr-muted">
                    {s.linked
                      ? 'Связь до ' + new Date(s.until * 1000).toLocaleString('ru-RU')
                      : 'Связь действует до 30 суток.'}{' '}
                    Перезапуск сервера удаляет связь. Все операции учебные.
                  </p>
                  {s.linked && (
                    <button className="btn" disabled={busy} onClick={() => show(panel.stamp)}>
                      Отозвать доступ
                    </button>
                  )}
                </div>
              </Card>
              {!!s.data?.inference?.orders.length && (
                <InferenceHistory
                  key={s.workspace + '-' + s.run}
                  v={s.data.inference}
                  panel={panel}
                  compact
                />
              )}
              {!!s.data?.storage?.orders.length && <StorageHistory v={s.data.storage} compact />}
              {s.data?.cloud && <CloudHistory c={s.data.cloud} compact />}
            </div>
          </div>
          {s.linked && revoke === panel.stamp && (
            <Dialog
              title="Отозвать доступ Web?"
              close={() => show(null)}
              footer={
                <>
                  <button className="btn" onClick={() => show(null)}>
                    Назад
                  </button>
                  <button
                    className="btn primary"
                    disabled={busy}
                    onClick={() => {
                      show(null)
                      send({ type: 'revoke' })
                    }}
                  >
                    Отозвать
                  </button>
                </>
              }
            >
              <p>
                Web скроет данные и удалит неподтверждённый запрос. Оплаченные заказы и файлы в браузере
                сохранятся.
              </p>
            </Dialog>
          )}
        </>
      )}
    </>
  )
}
