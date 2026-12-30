import { useEffect, useState } from 'react'
import {
  ArrowLeftIcon,
  CheckCircleIcon,
  ArrowCounterClockwiseIcon,
  WalletIcon,
  CpuIcon,
  GraphicsCardIcon,
  PlayIcon,
  CircleNotchIcon,
  SwapIcon,
  ImageIcon,
} from '@phosphor-icons/react'
import {
  Btn,
  Notice,
  Modal,
  Select,
  Pairs,
  PublicFields,
  Disclosure,
  useSession,
  picture,
  routeOrders,
} from './ui.jsx'
import { orv, scenes, placeOrder, settings, estimate, initialDraft, frameCount } from './model.js'

function ScenePicker({ close, choose, current }) {
  return (
    <Modal title="Выберите сцену" eyebrow="Orvion Client · Демо" wide close={close}>
      <p>Используйте тестовый проект Blender. Доступ к файлам компьютера не нужен.</p>
      <div className="scene-picker">
        {Object.entries(scenes).map(([key, title]) => (
          <button key={key} type="button" aria-pressed={key === current} onClick={() => choose(key)}>
            <img src={picture(key)} alt="" />
            <span>
              {title}
              {key === current && <CheckCircleIcon weight="fill" />}
            </span>
          </button>
        ))}
      </div>
    </Modal>
  )
}

export function Trial({ draft, patch, canRun }) {
  const { trial } = draft
  const [skip, setSkip] = useState(false)
  const running = ['first', 'second'].includes(trial)
  const done = trial === 'passed'
  if (trial === 'skipped')
    return (
      <Notice tone="orange" title="Проба пропущена">
        Ошибка в сцене может стоить всего заказа.{' '}
        <button className="link" type="button" disabled={!canRun} onClick={() => patch({ trial: 'first' })}>
          Запустить пробу
        </button>
      </Notice>
    )
  return (
    <div className={'trial' + (done ? ' passed' : '')} aria-live="polite">
      <div className="inline-title">
        {done ? (
          <CheckCircleIcon weight="fill" size={19} />
        ) : running ? (
          <CircleNotchIcon className="spin" size={19} />
        ) : (
          <ImageIcon size={19} />
        )}
        <b>
          {done
            ? 'Оба рендера совпали'
            : running
              ? 'Пробный рендер · ' + (trial === 'first' ? '1' : '2') + ' из 2'
              : 'Пробный рендер'}
        </b>
      </div>
      <p>
        {done
          ? 'Демо · Кадр 1 прошёл проверку. Списано 0 ORV.'
          : running
            ? 'Клиент имитирует расчёт первого кадра.'
            : 'Клиент дважды рассчитает первый кадр и сравнит результаты. Проба бесплатная.'}
      </p>
      {done ? (
        <div className="trial-images">
          {['Проба 1', 'Проба 2'].map((label) => (
            <figure key={label}>
              <img src={picture(draft.scene)} alt="" />
              <figcaption>{label}</figcaption>
            </figure>
          ))}
        </div>
      ) : null}
      {!done && !running && (
        <Btn className="full" icon={PlayIcon} onClick={() => patch({ trial: 'first' })} disabled={!canRun}>
          Запустить пробу
        </Btn>
      )}
      {running && <progress aria-label="Пробный рендер" max="2" value={trial === 'first' ? 0.5 : 1.5} />}
      {!done && !running && (
        <button type="button" className="skip-trial" disabled={!canRun} onClick={() => setSkip(true)}>
          Пропустить пробу
        </button>
      )}
      {skip && (
        <Modal
          close={() => setSkip(false)}
          title="Пропустить пробу?"
          eyebrow="Сцена Blender"
          footer={
            <>
              <Btn onClick={() => setSkip(false)}>Отмена</Btn>
              <Btn
                kind="danger"
                onClick={() => {
                  setSkip(false)
                  patch({ trial: 'skipped' })
                }}
              >
                Принимаю риск
              </Btn>
            </>
          }
        >
          <p>Клиент не проверил сцену. Ошибка в ней может стоить всего заказа.</p>
          <p>Если исполнитель верно обработает сцену с ошибкой, он получит оплату.</p>
        </Modal>
      )}
    </div>
  )
}

export function CreateOrder() {
  const { draft: d, setDraft, orders, addOrder, review, connected, balance } = useSession()
  const [picker, setPicker] = useState(false)
  const [resetting, setResetting] = useState(false)
  const e = estimate(d)
  const valid = !!d.title.trim() && e.countValid && e.rateValid
  const affordable = e.total <= balance
  const tried = d.trial === 'passed'
  const skipped = d.trial === 'skipped'
  const canConfirm = valid && affordable && (tried || skipped) && connected && d.accepted
  const patch = (fields, invalidate = false) =>
    setDraft((old) => ({ ...old, accepted: false, ...fields, ...(invalidate ? { trial: 'idle' } : {}) }))
  useEffect(() => {
    if (!['first', 'second'].includes(d.trial)) return
    const timer = setTimeout(
      () => setDraft((old) => ({ ...old, trial: old.trial === 'first' ? 'second' : 'passed' })),
      680,
    )
    return () => clearTimeout(timer)
  }, [d.trial, setDraft])
  const reviewOrder = () => {
    if (!canConfirm) return
    const id = 'B' + String(1 + Math.max(...orders.map((o) => Number(o.id.slice(1))))).padStart(3, '0')
    const order = placeOrder({ ...d, title: d.title.trim() }, id)
    review({
      title: 'Резерв для нового заказа',
      items: [
        ['Получатель', 'Резерв заказа ' + id],
        ['Заказ', order.title],
        ['Сцена', d.scene + '.blend'],
        ['Вычисление', settings[d.device].chip],
        ['Размер', d.quality],
        ['Число кадров', d.count],
        ['Цена кадра до', orv(e.rate)],
        ['Срок назначений', d.duration + ' ч'],
        ['Режим', d.mode],
        ['Проба', skipped ? 'Пропущена' : 'Рендеры совпали'],
        ['Сумма резерва', orv(e.total)],
        ['Останется доступно', orv(balance - e.total)],
      ],
      warning:
        (skipped ? 'Сцену не проверяли. ' : '') +
        'Резерв ограничит доступные средства. После расчёта клиент вернёт остаток.',
      accept: () => addOrder(order),
    })
  }
  const choose = (scene) => {
    const wasDefault = d.title === scenes[d.scene] || !d.title.trim()
    patch({ scene, title: wasDefault ? scenes[scene] : d.title }, true)
    setPicker(false)
  }
  return (
    <>
      <a href={routeOrders} className="back">
        <ArrowLeftIcon />
        Все заказы
      </a>
      <div className="page-head compact">
        <h1>Новый заказ</h1>
        <Btn icon={ArrowCounterClockwiseIcon} onClick={() => setResetting(true)}>
          Сбросить
        </Btn>
      </div>
      <div className="editor-columns">
        <div className="stack-gap">
          <section className="panel pad form-card">
            <h2>Сцена Blender</h2>
            <div className="scene-field">
              <img src={picture(d.scene)} alt={scenes[d.scene]} />
              <div>
                <b>{d.scene}.blend</b>
                <span>Демо-сцена · Cycles</span>
              </div>
              <Btn icon={SwapIcon} onClick={() => setPicker(true)}>
                Выбрать сцену
              </Btn>
            </div>
            <label>
              Название заказа
              <input
                value={d.title}
                maxLength={56}
                onChange={(event) => patch({ title: event.target.value })}
                aria-invalid={!d.title.trim() || undefined}
              />
              {!d.title.trim() && <span className="error-text">Введите название.</span>}
            </label>
            <div className="field-pair">
              <label>
                Количество кадров
                <input
                  type="number"
                  inputMode="numeric"
                  min={1}
                  max={1000}
                  value={d.count}
                  onChange={(event) => patch({ count: event.target.value })}
                  aria-invalid={!e.countValid || undefined}
                />
                {!e.countValid && <span className="error-text">Укажите целое число от 1 до 1 000.</span>}
              </label>
              <label>
                Разрешение
                <Select value={d.quality} onChange={(event) => patch({ quality: event.target.value }, true)}>
                  {['1280 × 720', '1920 × 1080', '3840 × 2160'].map((q) => (
                    <option key={q}>{q}</option>
                  ))}
                </Select>
              </label>
            </div>
            <fieldset className="devices">
              <legend>Устройство</legend>
              {Object.entries(settings).map(([key, { name, rate }]) => {
                const Icon = key === 'cpu' ? CpuIcon : GraphicsCardIcon
                return (
                  <button
                    key={key}
                    type="button"
                    aria-pressed={key === d.device}
                    onClick={() => {
                      if (key !== d.device)
                        patch({ device: key, rate: (rate / 1e6).toFixed(2).replace('.', ',') }, true)
                    }}
                  >
                    <Icon size={23} />
                    <span>{name}</span>
                    {d.device === key && <CheckCircleIcon weight="fill" size={18} />}
                  </button>
                )
              })}
            </fieldset>
          </section>
          <section className="panel pad form-card">
            <h2>Цена и сроки</h2>
            <div className="field-pair">
              <label>
                Лимит за принятый кадр, ORV
                <input
                  type="text"
                  inputMode="decimal"
                  value={d.rate}
                  maxLength={10}
                  onChange={(event) => patch({ rate: event.target.value })}
                  aria-invalid={!e.rateValid || undefined}
                />
                {!e.rateValid && <span className="error-text">Укажите от 0,01 до 10 ORV.</span>}
              </label>
              <label>
                Срок назначений
                <Select value={d.duration} onChange={(event) => patch({ duration: event.target.value })}>
                  {['6', '12', '24', '48', '72'].map((value) => (
                    <option key={value} value={value}>
                      {value} ч
                    </option>
                  ))}
                </Select>
              </label>
            </div>
            <div className="terms">
              <span>
                Аренда <b>30 мин</b>
              </span>
              <span>
                Проверка <b>15 мин</b>
              </span>
              <span>
                Возражение <b>60 мин</b>
              </span>
              <span>
                Решение <b>2 ч</b>
              </span>
            </div>
            <Disclosure title="Условия проверки и риски">
              <p>Проверяющий повторит рендер. Расходы по спору возможны даже при верном возражении.</p>
              <p>
                Риск расходов на новичков — до {orv(e.retry)}. Для исполнителя с историей — до{' '}
                {orv(e.checks + e.disputes + e.fees)}.
              </p>
              <p>
                Если заказчик передаст неверную сцену, исполнитель всё равно получит оплату за верный расчёт.
              </p>
            </Disclosure>
            <PublicFields />
          </section>
        </div>
        <aside className="panel pad quote">
          <h2>Резерв заказа</h2>
          <Pairs
            items={[
              ['Работа · ' + (e.countValid ? frameCount(e.count) : '—'), orv(e.work)],
              ['Проверка', orv(e.checks)],
              ['Споры', orv(e.disputes)],
              ['Комиссии', orv(e.fees)],
              ['Заявки новичков', orv(e.retry)],
              ['Хранение сцены', orv(e.storage)],
            ]}
          />
          <div className="total-quote">
            <b>Итого</b>
            <strong aria-live="polite">{e.countValid && e.rateValid ? orv(e.total) : '—'}</strong>
          </div>
          <span className="note">Доступно {orv(balance)}. Цены условные.</span>
          {!affordable && (
            <Notice tone="red">Не хватает {orv(e.total - balance)}. Уменьшите цену или число кадров.</Notice>
          )}
          <Trial draft={d} patch={patch} canRun={valid} />
          <label className="check">
            <input
              type="checkbox"
              checked={d.accepted}
              onChange={(event) => patch({ accepted: event.target.checked })}
            />
            <span>Выбираю Public. Исполнители и проверяющие увидят исходную сцену.</span>
          </label>
          <Btn kind="primary" className="full" icon={WalletIcon} onClick={reviewOrder} disabled={!canConfirm}>
            Проверить в кошельке
          </Btn>
          <p className="note">
            {!connected
              ? 'Сначала восстановите связь.'
              : !valid
                ? 'Проверьте поля заказа.'
                : !affordable
                  ? 'Сумма превышает доступный остаток.'
                  : !tried && !skipped
                    ? 'Сначала запустите пробу.'
                    : !d.accepted
                      ? 'Подтвердите режим Public.'
                      : 'До подтверждения в демо списание составит 0 ORV.'}
          </p>
        </aside>
      </div>
      {picker && <ScenePicker close={() => setPicker(false)} choose={choose} current={d.scene} />}
      {resetting && (
        <Modal
          title="Сбросить черновик?"
          close={() => setResetting(false)}
          footer={
            <>
              <Btn onClick={() => setResetting(false)}>Отмена</Btn>
              <Btn
                kind="danger"
                onClick={() => {
                  setDraft(initialDraft())
                  setResetting(false)
                }}
              >
                Сбросить черновик
              </Btn>
            </>
          }
        >
          <p>Параметры вернутся к исходным значениям. Клиент удалит результат пробы.</p>
        </Modal>
      )}
    </>
  )
}
