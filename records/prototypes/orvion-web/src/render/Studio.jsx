import { useEffect, useRef, useState } from 'react'
import {
  ArrowLeftIcon,
  ArrowRightIcon,
  ArrowsClockwiseIcon,
  CheckIcon,
  CheckCircleIcon,
  DesktopIcon,
  FileIcon,
  PlayIcon,
  ShieldCheckIcon,
} from '@phosphor-icons/react'
import { useSession, Badge, Btn, Notice, Pairs, Select, picture } from '../ui.jsx'
import { frameCount } from '../model.js'
import { cash, clock, jobId } from '../../../orvion-simulator/ui/network/model.js'
import {
  accessInfo,
  duration,
  outcomes,
  publicInfo,
  tiers,
} from '../../../orvion-simulator/ui/network/render/terms.js'
import { cleanBrief, demo, route, scenes } from './domain.js'
import { Approval, AppLink, Block, Head, Pending, imageSrc } from './parts.jsx'

const steps = ['Сцена', 'Параметры', 'Две пробы', 'Расчёт', 'Подтверждение']
const sameTrial = (pair) =>
  pair.length === 2 && pair[0].trial === pair[1].trial && pair[0].preview === pair[1].preview
const detail = { price: 'Низкие ставки', value: 'Цена и срок', adaptive: 'Больше исполнителей' }
const when = (a) =>
  a.seconds > a.brief.deadline
    ? 'Срок под риском'
    : a.nodes === 1
      ? 'Одна GPU'
      : a.seconds * 2 > a.brief.deadline
        ? 'Малый запас времени'
        : 'В пределах срока'

function Summary({ form, offer }) {
  const count = +form.last - +form.first + 1
  return (
    <section className="panel rw-feature rw-summary">
      <div className="rw-art">
        <img src={picture(form.scene)} alt={'Сцена «' + scenes[form.scene][0] + '»'} />
        <span>Cycles GPU · Public</span>
      </div>
      <div className="rw-pad rw-stack">
        <div>
          <h2>{form.title || 'Без названия'}</h2>
          <p className="rw-muted">
            Blender {form.blender} · {form.resolution}p ·{' '}
            {count > 0 ? frameCount(count) : 'Проверьте диапазон'}
          </p>
        </div>
        {offer ? (
          <Approval a={offer} />
        ) : (
          <>
            <Pairs
              items={[
                ['Первый кадр', form.first || '—'],
                ['Последний кадр', form.last || '—'],
                ['Память GPU', form.vram + ' ГБ'],
                ['В резерве', cash(0)],
              ]}
            />
            <p className="rw-muted">Пока это черновик. Баланс изменится после подтверждения в Desktop.</p>
          </>
        )}
      </div>
    </section>
  )
}

function Project({ form, update }) {
  return (
    <>
      <div className="rw-scenes">
        {Object.entries(scenes).map(([id, [title]]) => (
          <button
            type="button"
            key={id}
            className="rw-scene"
            aria-pressed={form.scene === id}
            onClick={() => update({ scene: id, title })}
          >
            <img src={picture(id)} alt="" />
            <strong>{title}</strong>
            {form.scene === id && <CheckCircleIcon weight="fill" size={25} />}
          </button>
        ))}
      </div>
      <label className="rw-label">
        Название заказа
        <input
          className="rw-input"
          maxLength={64}
          value={form.title}
          onChange={(e) => update({ title: e.target.value })}
        />
      </label>
      <div className="rw-row rw-file">
        <FileIcon size={26} />
        <div>
          <strong>{scenes[form.scene][1]}</strong>
          <small>{scenes[form.scene].slice(2).join(' · ')} · демо</small>
        </div>
        <Badge color="green">Зависимости на месте</Badge>
      </div>
      <p className="rw-muted">Выберите тестовую сцену. Макет не отправляет ваши файлы.</p>
    </>
  )
}

function Input({ label, name, form, update, decimal = false, min, max }) {
  return (
    <label className="rw-label">
      {label}
      <input
        className="rw-input"
        value={form[name]}
        type={decimal ? 'text' : 'number'}
        inputMode={decimal ? 'decimal' : 'numeric'}
        min={min}
        max={max}
        onChange={(e) => update({ [name]: e.target.value })}
      />
    </label>
  )
}
function Choice({ form, update, name, label, choices, suffix = '' }) {
  return (
    <label className="rw-label">
      {label}
      <Select label={label} value={form[name]} onChange={(e) => update({ [name]: e.target.value })}>
        {choices.map((v) => (
          <option key={v} value={v}>
            {v + suffix}
          </option>
        ))}
      </Select>
    </label>
  )
}
function Setup(props) {
  const { form, update } = props
  return (
    <>
      <div className="rw-fields">
        <Choice {...props} name="blender" label="Версия Blender" choices={['4.2', '4.3', '4.5']} />
        <Choice
          {...props}
          name="resolution"
          label="Разрешение"
          choices={[720, 1080, 2160, 4320]}
          suffix="p"
        />
        <Input {...props} name="first" label="Первый кадр" min={1} max={1e6} />
        <Input {...props} name="last" label="Последний кадр" min={1} max={1e6} />
        <Input {...props} name="vram" label="Память GPU, ГБ" min={1} max={512} />
        <label className="rw-label">
          Движок
          <input className="rw-input" readOnly value="Cycles GPU" />
        </label>
      </div>
      <p className="rw-muted">До 10 000 кадров за заказ. Проверка каждого кадра.</p>
      {form.first <= 37 && form.last >= 37 && (
        <label className="rw-check">
          <input
            type="checkbox"
            checked={form.outage}
            onChange={(e) => update({ outage: e.target.checked })}
          />
          <span>
            Смоделировать сбой кадра 37
            <small>Первая нода опоздает. После истечения аренды кадр вернётся в очередь.</small>
          </span>
        </label>
      )}
    </>
  )
}

function Trial({ form, trial, setTrial }) {
  const { panel } = useSession()
  const [fail, toggle] = useState(false)
  const [stage, setStage] = useState(0)
  const [error, message] = useState('')
  const seq = useRef(0)
  useEffect(
    () => () => {
      seq.current++
    },
    [],
  )
  const test = async () => {
    const id = ++seq.current
    message('')
    setTrial([])
    try {
      const brief = cleanBrief({ ...form, budget: demo.budget, risk: demo.risk, deadline: demo.deadline })
      const samples = []
      for (const n of [1, 2]) {
        setStage(n)
        const sample = await panel.read({ type: 'trial', brief, altered: n === 2 && fail })
        if (id !== seq.current) return
        samples.push(sample)
      }
      setTrial(samples)
      toggle(false)
    } catch (e) {
      message(e.message)
    } finally {
      setStage(0)
    }
  }
  const ok = sameTrial(trial)
  return (
    <>
      <p>Simulator дважды проверит первый кадр с одинаковыми параметрами. Обе пробы бесплатны.</p>
      <div className="rw-fields">
        {[0, 1].map((i) => (
          <div className="rw-trial" key={i}>
            {trial[i] ? (
              <img src={imageSrc(trial[i].preview)} alt={'Проба ' + (i + 1)} />
            ) : (
              <div>
                <PlayIcon size={26} />
              </div>
            )}
            <div className="rw-between">
              <strong>Проба {i + 1}</strong>
              <span>Кадр {form.first}</span>
            </div>
            {trial[i] && <code>{trial[i].trial}</code>}
          </div>
        ))}
      </div>
      {trial.length > 0 && (
        <Notice tone={ok ? 'green' : 'red'} title={ok ? 'Пробы совпали' : 'Пробы различаются'}>
          {ok
            ? 'Изображения первой и второй проб совпадают. Можно рассчитать резерв.'
            : 'Во второй пробе отличаются цвета. Повторите проверку. Резерв недоступен.'}
        </Notice>
      )}
      {error && <Notice tone="red">{error}</Notice>}
      <label className="rw-check">
        <input
          type="checkbox"
          checked={fail}
          disabled={!!stage}
          onChange={(e) => {
            toggle(e.target.checked)
            setTrial([])
          }}
        />
        Имитировать расхождение проб
      </label>
      <div>
        <Btn
          kind={ok ? '' : 'primary'}
          icon={trial.length ? ArrowsClockwiseIcon : PlayIcon}
          onClick={test}
          disabled={!!stage}
        >
          {stage ? 'Проба ' + stage + ' из 2…' : trial.length ? 'Повторить пробы' : 'Запустить две пробы'}
        </Btn>
      </div>
    </>
  )
}

function Estimate({ form, update, quotes, choose, strategy, refresh, waiting, problem }) {
  return (
    <>
      <div className="rw-fields rw-three">
        <Input form={form} update={update} label="Бюджет, ORV" name="budget" decimal />
        <Input form={form} update={update} label="Запас на риск, ORV" name="risk" decimal />
        <Input form={form} update={update} label="Срок, с" name="deadline" min={1} max={86400} />
      </div>
      <p className="rw-muted">
        Запас входит в бюджет и ограничивает доплату за новые попытки. Неиспользованные средства вернутся.
      </p>
      <div className="rw-between">
        <h3>Стратегия</h3>
        <Btn className="small" onClick={refresh} icon={ArrowsClockwiseIcon} disabled={waiting}>
          Обновить оценку
        </Btn>
      </div>
      {problem ? (
        <Notice tone="red">{problem}</Notice>
      ) : waiting ? (
        <p role="status">Сравниваем ставки GPU…</p>
      ) : (
        quotes && (
          <>
            <div className="rw-quotes" role="group" aria-label="Стратегия">
              {quotes.offers.map((a) => {
                const k = a.terms.strategy
                return (
                  <button className="rw-tier" aria-pressed={k === strategy} key={k} onClick={() => choose(k)}>
                    <span>
                      <strong>{tiers[k]}</strong>
                      <small>{detail[k]}</small>
                    </span>
                    <span>
                      <strong>{cash(a.estimate)}</strong>
                      <small>Резерв {cash(a.draft.budget)}</small>
                    </span>
                    <span>
                      <strong>
                        {duration(a.seconds)} · {a.nodes} GPU
                      </strong>
                      <small>{when(a)}</small>
                    </span>
                  </button>
                )
              })}
            </div>
            <p className="rw-muted">
              Прогноз на {clock(quotes.time)}. Цена включает работу, проверки и комиссию. Время указано без
              очереди. Споры и повторы могут изменить итог.
            </p>
          </>
        )
      )}
    </>
  )
}
function Consent({ a, ok, set }) {
  return (
    <>
      <Pairs
        items={[
          [tiers[a.terms.strategy] + ' · прогноз', cash(a.estimate) + ' · ' + duration(a.seconds)],
          ['Цена кадра до', cash(a.draft.limit)],
          ['Резерв до подтверждения', cash(0)],
          ['Срок назначений', duration(a.draft.deadline)],
          ['Аренда', duration(a.draft.lease)],
          ['Проверка и возражение', '6 с'],
          ['Решение спора', '12 с'],
        ]}
      />
      {a.seconds > a.brief.deadline && (
        <Notice tone="orange">
          Прогноз превышает срок назначений. Часть кадров может остаться в очереди.
        </Notice>
      )}
      <h3>
        <ShieldCheckIcon size={19} /> Открытые данные
      </h3>
      <p>{publicInfo}</p>
      <p>{accessInfo}</p>
      <label className="rw-check">
        <input type="checkbox" checked={ok} onChange={(e) => set(e.target.checked)} />
        Понимаю условия и режим Public
      </label>
    </>
  )
}

export function Studio() {
  const { s, panel, r, replaceRoute } = useSession()
  const [form, set] = useState(demo)
  const [step, setStep] = useState(0)
  const [trial, setTrial] = useState([])
  const [error, report] = useState('')
  const [strategy, choose] = useState('value')
  const [quotes, save] = useState(null)
  const [consent, agree] = useState(false)
  const [version, updateVersion] = useState(0)
  // Sidebar links can clear the hash query without unmounting this draft.
  // A saved address takes precedence over the current submission.
  const [submitted, remember] = useState('')
  const ticket = r.ticket?.includes('-inference-') ? '' : r.ticket || submitted
  const renderRequest = s.pending?.edit.offer || s.pending?.job
  const pending = renderRequest && ((!ticket && step === 0) || ticket === s.pending.ticket) ? s.pending : null
  const active = ticket || pending?.ticket
  const recorded = active && s.data.orders.find((o) => o.render?.ticket === active)
  const receipt = recorded
    ? { ticket: active, job: recorded.id, status: 'accepted' }
    : active && s.receipt?.ticket === active
      ? s.receipt
      : null
  const offer = quotes?.offers.find((a) => a.terms.strategy === strategy)
  const match = sameTrial(trial)
  // Without a wallet decision the server can have rejected stale trials.
  const repeatTrials = match && !receipt
  const go = (k) => {
    setStep(k)
    report('')
    agree(false)
    panel.clear()
    if (k === 3) save(null)
    window.scrollTo(0, 0)
    document.querySelector('main')?.focus({ preventScroll: true })
  }
  useEffect(() => {
    if (!r.ticket && active) replaceRoute(route('new', 0, { ticket: active }))
    if (receipt?.status === 'accepted' && receipt.job)
      location.replace(route('job', receipt.job, { frame: receipt.frame }))
  }, [r.ticket, active, receipt?.ticket])
  useEffect(() => {
    if (step !== 3 || s.pending) return
    let valid = true
    const id = setTimeout(async () => {
      try {
        const q = await panel.read({ type: 'estimate', brief: cleanBrief(form) })
        if (q.trial !== trial[0]?.trial || !match) throw Error('Повторите две пробы для текущих параметров.')
        if (valid) {
          save(q)
          report('')
        }
      } catch (e) {
        if (valid) {
          save(null)
          report(e.message)
        }
      }
    }, 200)
    return () => {
      valid = false
      clearTimeout(id)
    }
  }, [step, form, version, s.pending?.ticket, panel.read, trial])
  const update = (fields) => {
    set({ ...form, ...fields })
    report('')
    save(null)
    agree(false)
    if (step <= 1) setTrial([])
  }
  const next = () => {
    try {
      cleanBrief(step < 3 ? { ...form, budget: demo.budget, risk: demo.risk, deadline: demo.deadline } : form)
      go(step + 1)
    } catch (e) {
      report(e.message)
    }
  }
  const send = async () => {
    if (!consent || !offer || !match || s.pending || panel.busy || !s.ticketPrefix) return
    // Two tabs can submit different scenes against the same snapshot. Persist
    // the full ticket before Desktop can decide, even if the reply never arrives.
    const intent = crypto.randomUUID()
    const id = s.ticketPrefix + '-' + intent
    remember(id)
    agree(false)
    replaceRoute(route('new', 0, { ticket: id }))
    await panel.send({ type: 'propose', intent, offer, trial: trial.map((sample) => sample.trial) })
  }
  if (s.pending && !pending && !ticket)
    return (
      <>
        <Head title="Студия заказа" />
        <Notice title="В Desktop уже есть другой запрос" action={<AppLink />}>
          Завершите его в Desktop. Затем можно продолжить работу с этим черновиком.
        </Notice>
      </>
    )
  if (pending || receipt || ticket)
    return (
      <>
        <Head title={pending ? 'Запрос в Desktop' : 'Решение Desktop'} caption="Студия заказа · Шаг 5 из 5" />
        <div className="rw-stack">
          {pending ? (
            <Pending />
          ) : !receipt && panel.busy ? (
            <p role="status">
              {panel.uncertain ? 'Дождитесь сверки запроса.' : 'Отправляем запрос в Desktop…'}
            </p>
          ) : (
            <Notice
              tone={receipt?.status === 'accepted' ? 'green' : 'orange'}
              title={receipt ? outcomes[receipt.status] : 'Проверьте журнал заказов'}
            >
              {receipt?.job
                ? 'Заказ ' + jobId(receipt.job)
                : receipt
                  ? 'Новый резерв не создан.'
                  : 'Активного запроса нет. Сверьте список заказов перед повтором.'}
            </Notice>
          )}
          {pending?.edit.offer && (
            <div className="rw-split">
              <Block title={pending.edit.offer.brief.title}>
                <div className="rw-stack">
                  <Approval a={pending.edit.offer} full />
                </div>
              </Block>
              <Block title="Дальше в Desktop">
                <p>
                  Проверьте суммы и сроки. Подтвердите или отклоните запрос. После подтверждения заказ
                  появится здесь.
                </p>
              </Block>
            </div>
          )}
          {s.pending && !pending && (
            <Notice title="В Desktop другой запрос" action={<AppLink />}>
              Его решение не относится к этому черновику.
            </Notice>
          )}
          {!s.pending && !panel.busy && (
            <div className="button-row">
              <Btn href={route('orders')}>Заказы</Btn>
              <Btn
                kind="primary"
                onClick={() => {
                  remember('')
                  replaceRoute(route('new'))
                  if (repeatTrials) setTrial([])
                  go(repeatTrials ? 2 : match ? 3 : 0)
                }}
              >
                {repeatTrials ? 'Вернуться к пробам' : match ? 'Вернуться к расчёту' : 'Создать черновик'}
              </Btn>
            </div>
          )}
        </div>
      </>
    )
  if (s.public.admission)
    return (
      <>
        <Head title="Студия заказа" />
        <Notice
          title="Сейчас идёт опыт допуска"
          action={
            <AppLink app="simulator" page="scenarios">
              Сценарии
            </AppLink>
          }
        >
          Выберите обычный запуск в Simulator. Смена запуска заменит текущую сеть.
        </Notice>
      </>
    )
  const insufficient = offer?.draft.budget > s.data.account.available
  return (
    <>
      <Head title="Новый заказ" caption="Студия рендера · Blender">
        <Btn href={route('orders')}>К заказам</Btn>
      </Head>
      <ol className="rw-steps" aria-label="Шаги заказа">
        {steps.map((label, i) => (
          <li key={label} aria-current={i === step ? 'step' : undefined}>
            <button type="button" aria-label={label} onClick={() => go(i)} disabled={i >= step}>
              <span>{i < step ? <CheckIcon size={15} weight="bold" /> : i + 1}</span>
              {label}
            </button>
          </li>
        ))}
      </ol>
      <div className="rw-split rw-studio">
        <Block
          title={
            ['Выберите сцену', 'Параметры рендера', 'Проверка сцены', 'Стоимость и срок', 'Условия заказа'][
              step
            ]
          }
          extra={<Badge color="blue">Шаг {step + 1} из 5</Badge>}
        >
          <div className="rw-stack">
            {step === 0 && <Project form={form} update={update} />}
            {step === 1 && <Setup form={form} update={update} />}
            {step === 2 && <Trial form={form} trial={trial} setTrial={setTrial} />}
            {step === 3 && (
              <Estimate
                form={form}
                update={update}
                quotes={quotes}
                choose={choose}
                strategy={strategy}
                refresh={() => {
                  report('')
                  save(null)
                  updateVersion((v) => v + 1)
                }}
                waiting={!quotes && !error}
                problem={error}
              />
            )}
            {step === 4 && offer && <Consent a={offer} ok={consent} set={agree} />}
            {step !== 3 && error && <Notice tone="red">{error}</Notice>}
            {insufficient && (
              <Notice tone="orange">
                В кошельке {cash(s.data.account.available)}. Уменьшите бюджет или число кадров.
              </Notice>
            )}
            <div className="rw-footer">
              {step > 0 && (
                <Btn onClick={() => go(step - 1)} icon={ArrowLeftIcon} disabled={panel.busy}>
                  Назад
                </Btn>
              )}
              {step < 4 ? (
                <Btn
                  kind="primary"
                  disabled={(step === 2 && !match) || (step === 3 && (!offer || insufficient))}
                  onClick={next}
                >
                  {['К параметрам', 'К пробам', 'Рассчитать', 'К условиям'][step]}
                  <ArrowRightIcon size={17} />
                </Btn>
              ) : (
                <Btn
                  icon={DesktopIcon}
                  kind="primary"
                  disabled={panel.busy || !consent || insufficient}
                  onClick={send}
                >
                  Отправить в Desktop
                </Btn>
              )}
            </div>
          </div>
        </Block>
        <Summary form={form} offer={step >= 3 && offer} />
      </div>
    </>
  )
}
