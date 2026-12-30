import { useEffect, useState } from 'react'
import {
  CheckCircleIcon,
  ArrowRightIcon,
  ArrowCounterClockwiseIcon,
  PlugsConnectedIcon,
  PlusIcon,
  LinkBreakIcon,
  DesktopIcon,
  StackIcon,
  ArrowSquareOutIcon,
} from '@phosphor-icons/react'
import {
  roles,
  roleKeys,
  newNode,
  limitError,
  interrupts,
  orv,
  integer,
  periods,
  clock,
  finance,
  nodeLink,
} from './model.js'
import { Button, Dialog, Pairs, Select, Notice, useUI } from './ui.jsx'
import { Machine } from './Machine.jsx'
import { CommandDialog } from './Actions.jsx'
import { Issues } from './Dashboard.jsx'

function AddNode({ startRole }) {
  const { state, close, act } = useUI()
  const [role, setRole] = useState(startRole || 'compute')
  const [name, setName] = useState('')
  const [step, setStep] = useState(1)
  const [gpu, setGPU] = useState(false)
  const [progress, setProgress] = useState(0)
  const [accepted, setAccepted] = useState(false)
  const count = 1 + state.nodes.filter((n) => n.role === role).length
  const defaultName =
    { compute: 'Render', storage: 'Storage', hosting: 'Edge Lab', validator: 'Validator' }[role] +
    ' ' +
    String(count).padStart(2, '0')
  const finalName = name.trim() || defaultName
  const conflict = state.nodes.some((n) => n.name.toLowerCase() === finalName.toLowerCase())
  const valid = /^[\p{L}\p{N}][\p{L}\p{N} ._-]*$/u.test(finalName)
  const n = newNode(role, 'demo-' + (state.nodes.length + 1), finalName)
  if (role === 'compute') {
    n.limits.gpu = gpu
    n.limits.ram = 16
  }
  const tests = ['Связь с тестовым устройством', 'Проверка оборудования', 'Проверка роли и прав чтения']
  useEffect(() => {
    if (step !== 2) return
    setProgress(0)
    const ids = tests.map((_, i) => setTimeout(() => setProgress(i + 1), 270 * (i + 1)))
    return () => ids.forEach(clearTimeout)
  }, [step])
  const confirm = () => {
    if (step === 1) {
      setStep(2)
      return
    }
    if (act('add', null, n)) location.hash = nodeLink(n)
  }
  return (
    <Dialog
      title={step === 1 ? 'Добавить узел' : 'Проверка устройства'}
      subtitle={'Клиент Orvion · Демо · Шаг ' + step + ' из 2'}
      wide
      onClose={close}
      footer={
        <>
          <Button onClick={() => (step === 1 ? close() : setStep(1))}>
            {step === 1 ? 'Отмена' : 'Назад'}
          </Button>
          <Button
            kind="primary"
            icon={step === 1 ? ArrowRightIcon : PlusIcon}
            disabled={step === 1 ? conflict || !valid : !accepted || progress < 3}
            onClick={confirm}
          >
            {step === 1 ? 'Проверить устройство' : 'Добавить в демо'}
          </Button>
        </>
      }
    >
      {step === 1 ? (
        <>
          <p>
            Выберите роль тестового устройства. Для каждой роли клиент хранит отдельные ключи и лимиты.
          </p>
          <div className="choices">
            {roleKeys.map((key) => (
              <button
                key={key}
                aria-pressed={role === key}
                onClick={() => {
                  setRole(key)
                  setAccepted(false)
                }}
              >
                <Machine role={key} />
                <span>
                  <b>{roles[key].name}</b>
                  <small>{roles[key].thing}</small>
                </span>
                {key === role && <CheckCircleIcon weight="fill" size={19} />}
              </button>
            ))}
          </div>
          <label className="field">
            Имя узла
            <input
              maxLength={25}
              placeholder={defaultName}
              value={name}
              onChange={(e) => setName(e.target.value)}
              autoComplete="off"
            />
          </label>
          {conflict || !valid ? (
            <p role="alert" className="error-text">
              {conflict
                ? 'Такое имя уже занято.'
                : 'Начните с буквы или цифры. Допустимы пробел, точка, дефис и нижнее подчёркивание.'}
            </p>
          ) : (
            <p className="hint">Если поле пустое, имя будет «{defaultName}».</p>
          )}
          {role === 'compute' ? (
            <>
              <label className="check">
                <input type="checkbox" checked={gpu} onChange={(e) => setGPU(e.target.checked)} />
                Разрешить всю карту RTX 4090
              </label>
              <Notice level={gpu ? 'warn' : 'info'}>
                {gpu
                  ? 'Точный лимит GPU недоступен. Задание может занять всю карту и замедлить другие приложения.'
                  : 'Для малых заданий на CPU можно начать с 0 ORV. GPU останется выключенным.'}
              </Notice>
            </>
          ) : (
            <Notice>
              {role === 'validator'
                ? 'Сначала узел догонит реестр. Тестовое назначение и условный залог показаны отдельно.'
                : 'Клиент предложит свободные ресурсы. Договоры и начисления появятся только после назначения.'}
            </Notice>
          )}
        </>
      ) : (
        <>
          <div className="node-preview">
            <Machine role={role} />
            <div>
              <b>{finalName}</b>
              <small>
                {roles[role].name} · {n.device}
              </small>
            </div>
          </div>
          <div className="checks" aria-live="polite">
            {tests.map((t, i) => (
              <div key={t} className={i < progress ? 'passed' : ''}>
                <CheckCircleIcon weight={i < progress ? 'fill' : 'regular'} size={19} />
                {t}
                <small>{i < progress ? 'Готово' : i === progress ? 'Проверка…' : 'Ждёт'}</small>
              </div>
            ))}
          </div>
          <Pairs
            items={[
              ['Ядра CPU', n.limits.cpu + ' из 16'],
              ['Память', n.limits.ram + ' из 64 ГиБ'],
              ['Диск', integer(n.limits.disk) + ' ГиБ'],
              ['Трафик за 30 дней', integer(n.limits.traffic) + ' ГиБ'],
              ...(role === 'compute' ? [['GPU', gpu ? 'Вся карта' : 'Выключен']] : []),
            ]}
          />
          <label className="check">
            <input type="checkbox" checked={accepted} onChange={(e) => setAccepted(e.target.checked)} />
            Показать в кабинете показатели, журнал и начисления этого узла
          </label>
          <p className="hint">
            Демо проверяет вымышленное устройство. Оно не сканирует ваш компьютер и не запрашивает
            секреты.
          </p>
        </>
      )}
    </Dialog>
  )
}
function Limits({ node: n }) {
  const { close, act } = useUI()
  const [form, setForm] = useState(n.limits)
  const change = (key, value) => setForm((x) => ({ ...x, [key]: value }))
  const [consent, setConsent] = useState(false)
  const error = limitError(n, form)
  const risk = interrupts(n, form)
  const dirty = Object.keys(form).some((k) => form[k] !== n.limits[k])
  const num = (key, label, max) => (
    <label className="field">
      {label}
      <input
        type="number"
        value={form[key]}
        min={1}
        max={max}
        step={1}
        onChange={(e) => {
          change(key, e.target.value === '' ? '' : Number(e.target.value))
          setConsent(false)
        }}
      />
    </label>
  )
  return (
    <Dialog
      title="Лимиты ресурсов"
      subtitle={n.name + ' · Клиент Orvion · Демо'}
      onClose={close}
      footer={
        <>
          <Button onClick={close}>Отмена</Button>
          <Button
            kind="primary"
            onClick={() => act('limits', n, form)}
            disabled={!dirty || !!error || (risk && !consent)}
          >
            Сохранить в демо
          </Button>
        </>
      }
    >
      <div className="field-grid">
        {num('cpu', 'Ядра CPU из 16', 16)}
        {num('ram', 'Память из 64 ГиБ', 64)}
        {num('disk', 'Диск из 4 096 ГиБ', 4096)}
        {num('traffic', 'Трафик, ГиБ за 30 дней', 10000)}
      </div>
      {n.role === 'compute' ? (
        <>
          <label className="check">
            <input
              type="checkbox"
              checked={form.gpu}
              disabled={!n.gpuCapable}
              onChange={(e) => {
                change('gpu', e.target.checked)
                setConsent(false)
              }}
            />
            {n.gpuCapable ? 'Разрешить всю карту GPU' : 'На этом устройстве GPU недоступен'}
          </label>
          {form.gpu && (
            <p className="hint">Точный лимит GPU недоступен. Клиент сможет занять всю карту.</p>
          )}
          <div className="field">
            Расписание по UTC
            <Select label="Расписание" value={form.window} onChange={(v) => change('window', v)}>
              <option value="always">Круглосуточно</option>
              <option value="custom">Указать время</option>
            </Select>
          </div>
          {form.window === 'custom' && (
            <div className="field-grid">
              {[
                ['start', 'Начало'],
                ['end', 'Окончание'],
              ].map(([k, label]) => (
                <label key={k} className="field">
                  {label}
                  <input type="time" value={form[k]} onChange={(e) => change(k, e.target.value)} />
                </label>
              ))}
            </div>
          )}
        </>
      ) : (
        <Notice>
          Под договоры уже занято {integer(n.used)} ГиБ. Лимит диска нельзя опустить ниже этого значения.
        </Notice>
      )}
      {error ? (
        <p role="alert" className="error-text">
          {error}
        </p>
      ) : risk ? (
        <>
          <Notice level="warn" title="Задания не поместятся в новые лимиты">
            Клиент прервёт задания без оплаты. Число срывов увеличится на {n.tasks.length}.
          </Notice>
          <label className="check">
            <input type="checkbox" checked={consent} onChange={(e) => setConsent(e.target.checked)} />
            Подтверждаю остановку заданий
          </label>
        </>
      ) : (
        <p className="hint">После сохранения клиент повторит проверку среды.</p>
      )}
    </Dialog>
  )
}
export function Dialogs({ popup }) {
  const { state, close, open, act, problems, cash, hours } = useUI()
  const n = state.nodes.find((x) => x.id === popup.id)
  const [confirm, setConfirm] = useState(null)
  if (popup.kind === 'add') return <AddNode startRole={popup.meta} />
  if (popup.kind === 'command') return <CommandDialog node={n} command={popup.meta} />
  if (popup.kind === 'limits') return <Limits node={n} />
  const show = (title, children, footer, subtitle = 'Orvion Operator · Демо') => (
    <Dialog title={title} onClose={close} footer={footer} subtitle={subtitle}>
      {children}
    </Dialog>
  )
  switch (popup.kind) {
    case 'demo':
      if (confirm)
        return show(
          confirm === 'empty' ? 'Начать без узлов?' : 'Сбросить демо?',
          <p>
            Все изменения текущего сеанса исчезнут.{' '}
            {confirm === 'empty'
              ? 'Вы сможете добавить первое устройство с нулевым балансом.'
              : 'Вернутся шесть исходных узлов.'}
          </p>,
          <>
            <Button onClick={() => setConfirm(null)}>Отмена</Button>
            <Button kind="primary" onClick={() => act('reset', null, confirm)}>
              Продолжить
            </Button>
          </>,
        )
      return show(
        'Демо-режим',
        <>
          <p>Время и события меняются по вашим действиям. После перезагрузки вернутся исходные данные.</p>
          <Pairs
            items={[
              ['Время в демо', '30 декабря · ' + clock(state.minute) + ' UTC'],
              ['Связь с клиентом', state.connected ? 'Есть' : 'Нет'],
              ['Настоящие операции', 'Отключены'],
            ]}
          />
          <div className="menu-stack">
            <Button
              icon={state.connected ? LinkBreakIcon : PlugsConnectedIcon}
              onClick={() => open('client')}
            >
              {state.connected ? 'Проверить отключение клиента' : 'Подключить клиента'}
            </Button>
            <Button icon={StackIcon} onClick={() => setConfirm('empty')}>
              Начать без узлов
            </Button>
            <Button icon={ArrowCounterClockwiseIcon} onClick={() => setConfirm('reset')}>
              Сбросить демо
            </Button>
          </div>
          {import.meta.env.DEV && (
            <a className="text-link" href="?variant=A#/overview">
              Сравнить три варианта обзора <ArrowSquareOutIcon />
            </a>
          )}
        </>,
      )
    case 'account':
      return show(
        'Анна Волкова',
        <>
          <Pairs
            items={[
              ['Кабинет', 'Nova Studio'],
              ['Профиль', 'Оператор'],
              ['Режим', 'Демонстрационный'],
              ['Часовой пояс', 'UTC'],
            ]}
          />
          <Notice>
            Кабинет использует тестовые устройства. В нём нет доступа к секретам кошелька или ключам
            валидатора.
          </Notice>
          <Button onClick={() => open('client')} icon={DesktopIcon}>
            Связь с клиентом
          </Button>
        </>,
      )
    case 'alerts':
      return show(
        'Уведомления',
        state.connected ? <Issues compact /> : <p>Подключите клиент для чтения данных оператора.</p>,
        state.connected ? (
          <Button href="#/events" onClick={close}>
            Все события
          </Button>
        ) : (
          <Button onClick={() => act('connect')}>Подключить</Button>
        ),
      )
    case 'client':
      return show(
        'Связь с клиентом',
        <>
          <Notice
            level={state.connected ? 'ok' : 'warn'}
            title={state.connected ? 'Демо-клиент в сети' : 'Клиент отключён'}
          >
            Связь с панелью и доступность каждой машины проверяются отдельно.
          </Notice>
          <Pairs
            items={[
              ['Панель', 'Чтение показателей и журнала'],
              ['Управление', 'В окне клиента'],
              ['Ключи', 'Остаются на устройстве'],
              ['Источник', 'Тестовые данные'],
            ]}
          />
          <p>
            Если закрыть связь, панель скроет показатели. Работа на устройствах продолжится. Реального
            соединения в демо нет.
          </p>
        </>,
        <>
          <Button onClick={close}>Закрыть</Button>
          <Button kind="primary" onClick={() => act('connect')}>
            {state.connected ? 'Отключить в демо' : 'Подключить в демо'}
          </Button>
        </>,
      )
    case 'help':
      return show(
        'Что попробовать',
        <>
          <p>
            Выберите узел в обзоре или откройте его роль. Действия в окне клиента меняют только данные
            текущей вкладки.
          </p>
          <div className="help-list">
            {[
              [
                'compute',
                'Поставьте исполнителя на паузу. Завершите задания, дождитесь проверки и оплаты.',
              ],
              ['storage', 'Выберите узел без связи. Восстановите её и проверьте копии.'],
              ['hosting', 'Вызовите сбой реплики. После перезапуска повторите проверку.'],
              ['validator', 'Догоните реестр и сверьте журнал. Проверьте статус голосования.'],
            ].map(([r, s]) => (
              <a key={r} href={'#/' + r} onClick={close}>
                <Machine role={r} />
                <div>
                  <b>{roles[r].menu}</b>
                  <p>{s}</p>
                </div>
              </a>
            ))}
          </div>
          <p className="hint">Для начала с нуля откройте «Демо-режим» и выберите «Начать без узлов».</p>
        </>,
      )
    case 'income': {
      const data = finance(state, hours, n.id)
      return show(
        'Начисления узла',
        <>
          <Pairs
            items={[
              ['Узел', n.name],
              ...Object.entries(data.sources).map(([k, v]) => [k, orv(v) + ' ORV']),
              ['Итого за ' + periods.find((p) => p.hours === hours).name, orv(data.total) + ' ORV'],
            ]}
          />
          <p className="hint">
            Это подтверждённые суммы за выбранный период. Резервы и залог в них не входят.
          </p>
        </>,
        <Button onClick={close} href="#/earnings">
          Все начисления
        </Button>,
      )
    }
    case 'explain':
      return show(
        'Как считаются начисления',
        <>
          <p>
            График показывает только подтверждённые суммы. Точка соответствует{' '}
            {hours === 24 ? 'одному часу' : hours === 168 ? 'четырём часам' : 'одним суткам'}. Значение
            при наведении показывает конец интервала по UTC.
          </p>
          <p>
            Процент сравнивает выбранный период с предыдущим периодом той же длины. Если начислений раньше
            не было, процента нет.
          </p>
          <Notice>
            ORV от заказов, аренды и выпуска показаны отдельно в разделе «Начисления». Будущий доход
            неизвестен.
          </Notice>
        </>,
        <Button href="#/earnings" onClick={close}>
          Перейти к начислениям
        </Button>,
      )
    case 'stake':
      return show(
        'Условия залога',
        <>
          <Notice level="info" title="Тестовый состав">
            Состав комитета и суммы в демо условны. Макет не принимает ORV.
          </Notice>
          <Pairs
            items={[
              ['Узел', n.name],
              ['Залог в демо', integer(n.pledge) + ' ORV'],
              ['Вес', n.assigned ? '5' : 'Нет назначения'],
              ['Режим', 'Preferred'],
            ]}
          />
          <p>
            Простой сам по себе не уменьшает залог. После обрыва связи нужно сверить журнал до первого
            голоса.
          </p>
          <p>
            Операции с залогом требуют отдельного подтверждения владельца в кошельке. Перенос ключа голоса
            на вторую машину здесь недоступен.
          </p>
        </>,
      )
    default:
      return null
  }
}
