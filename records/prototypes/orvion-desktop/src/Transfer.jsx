import { useState, useRef } from 'react'
import {
  ArrowRightIcon,
  ArrowUpRightIcon,
  ArrowDownLeftIcon,
  CheckCircleIcon,
  CopyIcon,
  CheckIcon,
  ArrowsClockwiseIcon,
  LockKeyIcon,
  GlobeIcon,
  XCircleIcon,
} from '@phosphor-icons/react'
import { QRCodeSVG } from 'qrcode.react'
import { Button, Tool, Dialog, Notice, Pairs, Badge, useUI } from '../../orvion-operator/src/ui.jsx'
import { stamp, orv, integer } from '../../orvion-operator/src/model.js'
import {
  amount,
  addressOf,
  classes,
  contacts,
  feeFor,
  parseMoney,
  active,
  paymentError,
  recipientError,
  spendingReason,
  statuses,
} from './model.js'

const priceInput = (n) => orv(n).replace(/\s/g, '')
const modes = { private: 'Приватный', public: 'Публичный' }
export function Copy({ value }) {
  const ref = useRef(null)
  const [status, setStatus] = useState('')
  async function copy() {
    try {
      await navigator.clipboard.writeText(value)
      setStatus('Скопировано')
    } catch {
      ref.current.select()
      setStatus(document.execCommand?.('copy') ? 'Скопировано' : 'Скопируйте выделенный адрес')
    }
  }
  return (
    <div className="wallet-copy">
      <div>
        <input
          ref={ref}
          aria-label="Адрес для получения"
          readOnly
          value={value}
          onFocus={(e) => e.target.select()}
        />
        <Tool
          icon={status === 'Скопировано' ? CheckIcon : CopyIcon}
          label="Скопировать адрес"
          size={18}
          onClick={copy}
        />
      </div>
      {status && <small role="status">{status}</small>}
    </div>
  )
}
function CoinsField({ label, value, set, hint = '', max }) {
  return (
    <div className="amount-field">
      <label className="field">
        <span>{label}</span>
        <div>
          <input
            inputMode="decimal"
            placeholder="0,00"
            autoComplete="off"
            maxLength={16}
            value={value}
            onChange={(e) => set(e.target.value)}
            aria-label={label}
          />
          <span>ORV</span>
        </div>
      </label>
      {max && (
        <button className="text-link max-amount" onClick={max}>
          Всё доступное
        </button>
      )}
      {hint && <small>{hint}</small>}
    </div>
  )
}
export function Send() {
  const { state, run, open, close } = useUI()
  const { w } = state
  const [step, go] = useState(1),
    [address, to] = useState(''),
    [value, setValue] = useState('')
  const [tier, choose] = useState('Standard'),
    [mode, visibility] = useState(state.privateMode ? 'private' : null)
  const [cap, setCap] = useState(null),
    [consent, agree] = useState(false)
  const { fee, base, extra } = feeFor(tier, mode)
  const limit = cap ?? priceInput(2 * fee)
  const t = {
    address: address.trim(),
    value: parseMoney(value),
    tier,
    mode,
    limit: parseMoney(limit),
    consent,
    deadline: 9600,
  }
  const error = paymentError(state, t)
  const showError = !!(value || cap !== null || (t.address && recipientError(w, t.address)))
  const total = t.value === null ? null : t.value + fee
  const recipient = contacts.find((c) => c.address === t.address)
  const chooseMode = (v) => {
    visibility(v)
    agree(false)
  }
  const submit = () => {
    if (error) return
    if (step === 1) {
      go(2)
      return
    }
    const next = run('send', t)
    if (next) open('tx', next.w.list[0])
  }
  const blocked = spendingReason(state)
  if (blocked)
    return (
      <Dialog
        title="Перевод недоступен"
        onClose={close}
        footer={
          <Button kind="primary" onClick={close}>
            Понятно
          </Button>
        }
      >
        <Notice level="warn">{blocked}</Notice>
      </Dialog>
    )
  if (!mode)
    return (
      <Dialog
        title="Приватный режим недоступен"
        onClose={close}
        subtitle="Orvion Wallet · Демо"
        footer={
          <>
            <Button onClick={close}>Закрыть</Button>
            <Button onClick={() => chooseMode('public')}>Новый публичный перевод</Button>
          </>
        }
      >
        <Notice level="warn">
          Ничего не отправлено. Для публичного перевода понадобится отдельное согласие.
        </Notice>
      </Dialog>
    )
  return (
    <Dialog
      key={step}
      wide
      title={step === 1 ? 'Отправить ORV' : 'Проверьте перевод'}
      subtitle={'Orvion Wallet · Шаг ' + step + ' из 2'}
      onClose={close}
      footer={
        <>
          <Button
            onClick={() => {
              if (step === 1) close()
              else {
                go(1)
                agree(false)
              }
            }}
          >
            {step === 1 ? 'Отмена' : 'Назад'}
          </Button>
          <Button
            icon={step === 1 ? ArrowRightIcon : CheckCircleIcon}
            kind="primary"
            onClick={submit}
            disabled={!!error || (step === 2 && mode === 'public' && !consent)}
          >
            {step === 1 ? 'Проверить перевод' : 'Подтвердить в демо'}
          </Button>
        </>
      }
    >
      {step === 1 ? (
        <>
          <div className="pay-to">
            <label className="field">
              Получатель
              <input
                placeholder="orv_demo_name_1234"
                autoComplete="off"
                spellCheck="false"
                value={address}
                onChange={(e) => to(e.target.value)}
                maxLength={50}
              />
            </label>
            <div className="contact-options">
              {contacts.map((c) => (
                <button key={c.name} onClick={() => to(c.address)} aria-pressed={c.address === address}>
                  {c.name}
                </button>
              ))}
            </div>
          </div>
          <CoinsField
            label="Сумма"
            value={value}
            set={setValue}
            max={() => setValue(priceInput(Math.max(0, w.free - fee)))}
            hint={'Доступно ' + amount(w.free)}
          />
          <div className="desk-choice">
            <b>Режим перевода</b>
            <div className="segments" role="group" aria-label="Режим перевода">
              {Object.entries(modes).map(([id, name]) => {
                const Icon = id === 'private' ? LockKeyIcon : GlobeIcon
                return (
                  <button
                    key={id}
                    aria-pressed={mode === id}
                    disabled={id === 'private' && !state.privateMode}
                    onClick={() => chooseMode(id)}
                  >
                    <Icon size={16} />
                    {name}
                  </button>
                )
              })}
            </div>
          </div>
          {mode === 'public' && (
            <Notice level="warn">Отправитель, получатель, сумма и время будут открыты в модели.</Notice>
          )}
          <div className="tier-picker">
            <b>Класс комиссии</b>
            <div>
              {classes.map((c) => (
                <button key={c} aria-pressed={c === tier} onClick={() => choose(c)}>
                  <b>{c}</b>
                  <small>{amount(feeFor(c, mode).fee)}</small>
                </button>
              ))}
            </div>
            <small>
              {tier === 'Priority'
                ? 'Надбавка составляет 25 % базы.'
                : tier === 'Economy'
                  ? 'Экономный класс. Время подтверждения зависит от спроса.'
                  : 'Обычный класс без надбавки.'}
            </small>
          </div>
          <details className="fee-cap">
            <summary>Лимит комиссии · {limit || '0'} ORV</summary>
            <CoinsField
              value={limit}
              set={setCap}
              label="Лимит комиссии"
              hint="Списание не превысит лимит. По умолчанию лимит равен двум оценкам комиссии."
            />
          </details>
          <div className="total-result">
            <b>Всего к списанию</b>
            <strong>{total === null ? '—' : amount(total)}</strong>
          </div>
          {error && showError && (
            <p className="error-text" role="alert">
              {error}
            </p>
          )}
        </>
      ) : (
        <>
          <div className="tx-display">
            <span className="square-icon blue">
              <ArrowUpRightIcon size={23} />
            </span>
            <strong>{amount(t.value)}</strong>
            <small>{recipient?.name || 'Перевод по адресу'}</small>
          </div>
          <Pairs
            items={[
              ['Адрес', <code>{t.address}</code>],
              ['Сеть', 'Orvion Demo'],
              ['Режим', modes[mode]],
              ['Класс комиссии', tier],
              ['База', amount(base)],
              ['Надбавка', amount(extra)],
              ['Лимит комиссии', amount(t.limit)],
              ['Срок', 'До высоты ' + integer(t.deadline)],
            ]}
          />
          <div className="total-result">
            <b>Всего к списанию</b>
            <strong>{amount(total)}</strong>
          </div>
          <p className="hint">
            После успешного перевода останется {amount(w.free - total)}. При отказе получателя после
            резерва спишется только база {amount(base)}.
          </p>
          {mode === 'public' && (
            <label className="check public-check">
              <input type="checkbox" checked={consent} onChange={(e) => agree(e.target.checked)} />
              Подтверждаю публичный перевод. Все увидят отправителя, получателя, сумму и время.
            </label>
          )}
          <Notice>Демо не подписывает операции и не отправляет средства в сеть.</Notice>
        </>
      )}
    </Dialog>
  )
}
export function Receive() {
  const { state, open, close, run } = useUI()
  const { w } = state
  const [input, edit] = useState('')
  const value = input ? parseMoney(input) : null
  const valid = !input || (value !== null && value > 0 && value <= 999999000000)
  const code = addressOf(w)
  const pending = w.list.find((x) => x.state === 'incoming')
  function incoming() {
    if (pending) {
      open('tx', pending)
      return
    }
    const next = run('receive', value ?? 25000000)
    if (next) open('tx', next.w.list[0])
  }
  return (
    <Dialog
      title="Получить ORV"
      subtitle="Orvion Wallet · Демо"
      onClose={close}
      footer={
        <>
          <Button onClick={close}>Закрыть</Button>
          <Button
            kind="primary"
            icon={ArrowDownLeftIcon}
            onClick={incoming}
            disabled={!valid || state.net !== 'online'}
          >
            {pending ? 'Проверить поступление' : 'Получить в демо'}
          </Button>
        </>
      }
    >
      <div className="receive-top">
        <div className="qr">
          <QRCodeSVG
            value={'orvion-demo:' + code + (value && valid ? '?amount=' + value / 1e6 : '')}
            size={164}
            marginSize={2}
            level="M"
            title="QR-код учебного адреса"
          />
        </div>
        <p>Только для демо-сети Orvion</p>
      </div>
      <Copy key={code} value={code} />
      <Button
        kind="small"
        className="fresh-address"
        icon={ArrowsClockwiseIcon}
        onClick={() => {
          run('address')
          open('receive')
        }}
      >
        Новый адрес
      </Button>
      {!pending && (
        <CoinsField
          label="Сумма по запросу"
          value={input}
          set={edit}
          hint="Если оставить поле пустым, в примере поступит 25 ORV."
        />
      )}
      {!valid && (
        <p className="error-text" role="alert">
          Укажите положительную сумму до 999 999 ORV. Допустимо до 6 знаков после запятой.
        </p>
      )}
      {state.net !== 'online' ? (
        <Notice level="warn">Для проверки поступления восстановите связь с сетью.</Notice>
      ) : (
        <p className="hint">QR-код содержит учебный адрес. Настоящие средства здесь получить нельзя.</p>
      )}
    </Dialog>
  )
}
export function Details({ entry: x }) {
  const { state, run, close, open } = useUI()
  if (!x) return null
  const outgoing = x.type === 'send',
    failed = x.state === 'rejected',
    plus = x.type === 'earn' || x.type === 'receive'
  const isOffline = state.net !== 'online'
  const [status, color] = statuses[x.state]
  const Icon = failed ? XCircleIcon : plus ? ArrowDownLeftIcon : outgoing ? ArrowUpRightIcon : LockKeyIcon
  const prompts = {
    incoming: ['Ожидается зачисление', 'Эта сумма пока не входит в баланс.', 'Подтвердить поступление'],
    accepted: [
      'Принят, ждём решения',
      'Деньги ещё не переведены. Сумма с комиссией находится в резерве.',
      'Проверить статус',
    ],
    unknown: [
      'Исход неизвестен',
      'Связь пропала после отправки. Не платите заново. Проверьте тот же платёж.',
      'Уточнить статус',
    ],
    decided:
      x.outcome === 'abort'
        ? [
            'Перевод не состоится',
            'Получатель отказал после резерва. Ждём возврата суммы за вычетом базы.',
            'Обновить баланс',
          ]
        : [
            'Перевод состоится',
            'Решение принято. Кошелёк ждёт применения с обеих сторон.',
            'Обновить баланс',
          ],
    rejected: [
      'Не переведено',
      'Списана только базовая комиссия. Остальная часть резерва вернулась в доступный остаток.',
    ],
    applied: [
      outgoing ? 'Переведено' : 'Зачислено',
      outgoing ? 'Обе стороны применили перевод.' : 'Средства уже входят в доступный остаток.',
    ],
    reserved: ['Средства в резерве', 'Сумма недоступна до расчёта. Резерв входит в общий баланс.'],
  }
  const [title, message, button] = prompts[x.state]
  const trigger = () => {
    const next = isOffline ? run('network', 'online') : run('advance', x.id)
    if (next) open('tx', x)
  }
  const rows = [
    ['Номер операции', x.id],
    ['Время', stamp(x.at) + ' UTC'],
    ['Назначение', x.subtitle],
  ]
  if (x.address) rows.push([outgoing ? 'Получатель' : 'Отправитель', <code>{x.address}</code>])
  if (x.target) rows.push(['Адрес получения', <code>{x.target}</code>])
  if (x.mode) rows.push(['Режим', modes[x.mode]])
  if (x.tier)
    rows.push(
      ['Класс', x.tier],
      ['Комиссия', amount(failed ? x.base : x.fee)],
      [active(x) ? 'В резерве' : 'Списано', amount(failed ? x.base : x.value + x.fee)],
    )
  if (x.limit) rows.push(['Лимит комиссии', amount(x.limit)])
  if (x.deadline) rows.push(['Срок', 'Высота ' + integer(x.deadline)])
  return (
    <Dialog
      subtitle={'Orvion Wallet · ' + x.id}
      title={title}
      onClose={close}
      footer={
        <>
          {x.node && state.nodes.some((n) => n.id === x.node) && (
            <Button href={'#/nodes/' + x.node} onClick={close}>
              Открыть узел
            </Button>
          )}
          {x.state === 'reserved' && <Button onClick={() => open('reserves')}>Резервы</Button>}
          <Button onClick={close} kind={button ? '' : 'primary'}>
            {button ? 'Закрыть' : 'Готово'}
          </Button>
          {button && (
            <Button icon={ArrowsClockwiseIcon} onClick={trigger} kind="primary">
              {isOffline ? 'Восстановить связь' : button}
            </Button>
          )}
        </>
      }
    >
      <div className="tx-display">
        <span className={'square-icon ' + color}>
          <Icon size={23} />
        </span>
        <strong>{amount(x.value)}</strong>
        <span>{x.title}</span>
        <Badge hue={color}>{status}</Badge>
      </div>
      <Notice
        level={
          failed
            ? 'error'
            : x.state === 'unknown' || (x.outcome === 'abort' && x.state === 'decided')
              ? 'warn'
              : x.state === 'applied'
                ? 'ok'
                : 'info'
        }
      >
        {message}
      </Notice>
      <Pairs items={rows} />
    </Dialog>
  )
}
