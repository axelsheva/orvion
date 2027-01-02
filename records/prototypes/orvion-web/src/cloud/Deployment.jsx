import { useEffect, useMemo, useRef, useState } from 'react'
import {
  ArrowClockwiseIcon,
  FileArrowUpIcon,
  FileCodeIcon,
  DownloadSimpleIcon,
  CalculatorIcon,
  CubeIcon,
  DatabaseIcon,
  DesktopIcon,
  GlobeHemisphereWestIcon,
  CircleIcon,
} from '@phosphor-icons/react'
import { Badge, Btn, Disclosure, Notice, Pairs, Select, Stepper, useSession } from '../ui.jsx'
import { Head, Block } from '../render/parts.jsx'
import { saveFile } from '../../../orvion-simulator/ui/Details.jsx'
import { route, toMicros } from '../render/domain.js'
import { amount, areas, decodeFile, example, manifest, names, orv, readShop } from './shop.js'
import { Replay, Funds } from './parts.jsx'

function useDocument(draft) {
  return useMemo(() => {
    try {
      return { spec: readShop(draft.text, draft.rate) }
    } catch (e) {
      return { error: e.message }
    }
  }, [draft.text, draft.rate])
}

function Field({ title, options, value, onChange }) {
  return (
    <label className="cw-field">
      {title}
      <Select label={title} value={value} onChange={(e) => onChange(Number(e.target.value))}>
        {options.map(([v, label]) => (
          <option key={v} value={v}>
            {label}
          </option>
        ))}
      </Select>
    </label>
  )
}

function Config({ spec, c, change }) {
  const set = (delta) => change({ ...spec, ...delta })
  return (
    <div className="rw-stack">
      <div className="cw-spec">
        <div className="rw-between">
          <h3>
            <CubeIcon size={20} className="rw-blue" />
            API · NestJS
          </h3>
          <Badge color="blue">Standard</Badge>
        </div>
        <div className="rw-between">
          <span>Реплики API</span>
          <Stepper
            label="Реплики API"
            min={3}
            max={5}
            value={spec.replicas}
            onChange={(replicas) => set({ replicas })}
          />
        </div>
        <div className="rw-fields">
          <Field
            title="Образ API"
            options={[
              [1, names[1]],
              [2, names[2]],
            ]}
            value={spec.image}
            onChange={(image) => set({ image })}
          />
          <Field
            title="Порт"
            options={[...new Set([3000, 8080, spec.port])].map((n) => [n, n])}
            value={spec.port}
            onChange={(port) => set({ port })}
          />
        </div>
        <div className="cw-tags">
          <span>{spec.cpu} mCPU</span>
          <span>{spec.memory} МиБ</span>
          <span>db_url</span>
        </div>
      </div>
      <div className="cw-spec">
        <div className="rw-between">
          <h3>
            <DatabaseIcon size={20} className="rw-purple" />
            БД · PostgreSQL
          </h3>
          <Badge color="orange">Economy</Badge>
        </div>
        <div className="cw-tags">
          <span>1 реплика</span>
          <span>{spec.dbCpu} mCPU</span>
          <span>{spec.dbMemory} МиБ</span>
          <span>db_password</span>
        </div>
        <div className="rw-between">
          <span>Том data · 3 копии</span>
          <Stepper
            label="Размер тома"
            min={c?.spec.disk || 1}
            max={1024}
            step={5}
            suffix="ГиБ"
            value={spec.disk}
            onChange={(disk) => set({ disk })}
          />
        </div>
      </div>
      <div className="cw-spec">
        <h3>
          <GlobeHemisphereWestIcon size={19} />
          Сеть private
        </h3>
        <fieldset className="cw-areas">
          <legend>Регионы</legend>
          {Object.entries(areas).map(([key, title]) => (
            <label key={key}>
              <input
                type="checkbox"
                checked={spec.regions.includes(key)}
                disabled={spec.regions.length === 1 && spec.regions[0] === key}
                onChange={(e) =>
                  set({
                    regions: e.target.checked
                      ? [...spec.regions, key]
                      : spec.regions.filter((r) => r !== key),
                  })
                }
              />
              {title}
            </label>
          ))}
        </fieldset>
        <label className="rw-check">
          <input
            type="checkbox"
            checked={spec.browser}
            onChange={(e) => set({ browser: e.target.checked })}
          />
          HTTPS через шлюз
        </label>
        <label className="rw-check">
          <input type="checkbox" checked={spec.check} onChange={(e) => set({ check: e.target.checked })} />
          Проверка API с чтением БД
        </label>
      </div>
      {c ? (
        <p className="rw-muted">
          Ставка одной реплики API на этот запуск — {amount(spec.apiRate)} / ч. Её задаёт первая ревизия.
        </p>
      ) : (
        <Field
          title="Ставка API за час в Simulator"
          options={[
            [30000, '0,03 ORV · обычная'],
            [40000, '0,04 ORV · до остановки'],
          ]}
          value={spec.apiRate}
          onChange={(apiRate) => set({ apiRate })}
        />
      )}
      <Btn kind="primary" icon={CalculatorIcon} href={route('plan')}>
        Рассчитать план
      </Btn>
    </div>
  )
}

export function Deployment({ draft, c, edit }) {
  const { spec, error } = useDocument(draft)
  const [problem, report] = useState('')
  const [loading, load] = useState(false)
  const file = useRef()
  const area = useRef()
  const nums = useRef()
  const update = (text, rate = draft.rate) => {
    report('')
    edit({ ...draft, text, rate, note: '', revision: c?.revision || 0 })
  }
  const upload = async (e) => {
    const f = e.target.files?.[0]
    if (!f) return
    e.target.value = ''
    load(true)
    try {
      const next = await decodeFile(f)
      readShop(next, draft.rate)
      update(next)
    } catch (e) {
      report(e.message + ' Прежний документ сохранён.')
    } finally {
      load(false)
    }
  }
  const revert = () => {
    const value = c?.spec || example
    update(manifest(value), value.apiRate)
    area.current.focus()
    area.current.scrollTop = 0
  }
  return (
    <>
      <Head title="Развёртывание" caption="shop · Документ версии 1 · Тестовые образы">
        <input
          type="file"
          hidden
          ref={file}
          aria-label="Файл манифеста"
          accept=".yaml,.yml"
          onChange={upload}
        />
        <Btn icon={FileArrowUpIcon} onClick={() => file.current.click()} disabled={loading}>
          {loading ? 'Читаем YAML…' : 'Загрузить YAML'}
        </Btn>
      </Head>
      {problem && <Notice tone="red">{problem}</Notice>}
      <div className="cw-two cw-form">
        <Block
          cls="rw-flush"
          title={
            <span className="cw-label">
              <FileCodeIcon size={19} />
              shop.yaml
            </span>
          }
          extra={<Badge value={error ? ['Ошибка', 'red'] : ['Документ верен', 'green']} />}
        >
          <div className="cw-editor">
            <div ref={nums} aria-hidden="true">
              {Array.from({ length: draft.text.split('\n').length }, (_, i) => i + 1).join('\n')}
            </div>
            <textarea
              ref={area}
              spellCheck="false"
              autoCorrect="off"
              autoCapitalize="off"
              wrap="off"
              aria-label="Манифест YAML"
              aria-invalid={!!error}
              value={draft.text}
              disabled={loading}
              onScroll={(e) => {
                nums.current.scrollTop = e.currentTarget.scrollTop
              }}
              onChange={(e) => update(e.target.value)}
            />
          </div>
          <div className="rw-list-foot">
            <Btn icon={ArrowClockwiseIcon} disabled={loading} onClick={revert}>
              {c ? 'Вернуть текущий YAML' : 'Вернуть пример'}
            </Btn>
            <Btn
              disabled={loading || !!error}
              icon={DownloadSimpleIcon}
              onClick={() => saveFile(new Blob([draft.text], { type: 'application/yaml' }), 'shop.yaml')}
            >
              Скачать YAML
            </Btn>
          </div>
        </Block>
        <Block title="Параметры приложения" extra={c && <Badge color="blue">Ревизия {c.revision}</Badge>}>
          {loading ? (
            <p role="status">Читаем YAML…</p>
          ) : error ? (
            <Notice
              title="Проверьте документ"
              tone="red"
              action={<Btn onClick={revert}>Восстановить YAML</Btn>}
            >
              {error}
            </Notice>
          ) : (
            <Config c={c} spec={spec} change={(value) => update(manifest(value), value.apiRate)} />
          )}
        </Block>
      </div>
      <p className="rw-muted">
        UTF-8 · До 32 КиБ. Укажите только имена переменных. Не вставляйте ключи и пароли. Изменение параметров
        справа заново формирует YAML без комментариев.
      </p>
    </>
  )
}

function Deltas({ prior, spec }) {
  const fields = [
    ['Образ API', (s) => names[s.image]],
    ['Реплики API', (s) => s.replicas],
    ['API · CPU и RAM', (s) => s.cpu + ' mCPU · ' + s.memory + ' МиБ'],
    ['База данных', (s) => s.dbCpu + ' mCPU · ' + s.dbMemory + ' МиБ'],
    ['Том data', (s) => s.disk + ' ГиБ × 3'],
    ['Регионы', (s) => s.regions.map((k) => areas[k]).join(', ')],
    ['Доступ к API', (s) => s.port + (s.browser ? ' · HTTPS' : ' · резолвер')],
    ['Проверка БД', (s) => (s.check ? 'Включена' : 'Нет')],
    ['Запас запуска', (s) => s.startExtra],
    ['Лимит на 30 дней', (s) => amount(s.cap)],
  ]
  const shown = fields.filter(([, field]) => !prior || field(prior) !== field(spec))
  return (
    <div className="cw-diff">
      <div>
        <span>Параметр</span>
        <span>Сейчас</span>
        <span>После</span>
      </div>
      {shown.map(([label, field]) => (
        <div key={label}>
          <span>{label}</span>
          <span>{prior ? field(prior) : '—'}</span>
          <strong>{field(spec)}</strong>
        </div>
      ))}
      {shown.length === 0 && <p className="rw-muted">Конфигурация останется прежней.</p>}
      {prior &&
        ['image', 'regions', 'cpu', 'memory', 'port', 'dbCpu', 'dbMemory'].some(
          (key) => JSON.stringify(prior[key]) !== JSON.stringify(spec[key]),
        ) && (
          <p className="rw-muted">
            При обновлении модель одновременно заменит все реплики изменённого сервиса. До проверки готовности
            возможен перерыв в работе.
          </p>
        )}
    </div>
  )
}

function PriceTable({ q, spec, c }) {
  const p = q.price
  return (
    <Block title="Прогноз на 30 дней" extra={<Badge color="blue">720 часов</Badge>}>
      <div className="cw-prices">
        {[
          ['API · ' + spec.replicas + ' × ' + orv(spec.apiRate), p.api, 'blue'],
          ['PostgreSQL · 1 × 0,04', p.database, 'purple'],
          ['Том · ' + spec.disk + ' ГиБ × 3', p.storage, 'teal'],
        ].map(([label, cost, tone]) => (
          <div key={label}>
            <span>
              <CircleIcon size={9} weight="fill" className={'rw-' + tone} />
              {label}
            </span>
            <b>{amount(cost * 720)}</b>
          </div>
        ))}
        <div>
          <span>Итого за работу</span>
          <strong>{amount(p.period)}</strong>
        </div>
        <div>
          <span>Хранение после остановки · 192 ч</span>
          <b>{amount(p.tail)}</b>
        </div>
      </div>
      <div className="cw-total">
        <span>Прогноз с хранением</span>
        <strong>{amount(p.forecast)}</strong>
      </div>
      {c && (
        <p className="rw-muted">
          Изменение за 720 ч · {p.forecast > c.price.forecast ? '+' : ''}
          {amount(p.forecast - c.price.forecast)}. Ранее оплаченные часы не пересчитываются.
        </p>
      )}
    </Block>
  )
}

export function PendingPlan({ c }) {
  const { s } = useSession()
  const q = s.pending.edit.approval
  const spec = q.change.spec
  return (
    <>
      <Head title="План и бюджет" caption={'shop · Ревизия ' + q.revision + ' · Передано в Desktop'}>
        <Btn icon={FileCodeIcon} href={route('deploy')}>
          Открыть черновик
        </Btn>
      </Head>
      <div className="cw-two cw-plan">
        <div className="rw-stack">
          <Block title="Отправленный план">
            <Deltas prior={c?.spec} spec={spec} />
          </Block>
          <Notice>
            Условия запроса зафиксированы. Чтобы отправить другие условия, отзовите запрос и измените
            черновик.
          </Notice>
        </div>
        <div className="rw-stack">
          <Block title="На подтверждении">
            <Pairs
              items={[
                ['Внести в резерв', amount(q.amount)],
                ['Ставка одной реплики API', amount(spec.apiRate) + ' / ч'],
                ['Цена часа', amount(q.price.hourly)],
                ['Предел периода', amount(spec.cap)],
                ['Свободно после резерва на хранение', amount(q.freeAfter)],
              ]}
            />
          </Block>
          <PriceTable q={q} spec={spec} c={c} />
        </div>
      </div>
    </>
  )
}

export function Plan({ draft, c, edit, propose }) {
  const { s, panel } = useSession()
  const { spec, error } = useDocument(draft)
  const [quote, set] = useState(null)
  const [problem, report] = useState('')
  const [nonce, refresh] = useState(0)
  const [busy, wait] = useState(false)
  const funding = toMicros(draft.reserve)
  const unchanged =
    c &&
    !c.stopped &&
    !c.deleteAt &&
    spec &&
    Object.keys(spec).every((key) => JSON.stringify(c.spec[key]) === JSON.stringify(spec[key]))
  const old = draft.revision !== (c?.revision || 0)
  const invalid =
    error ||
    (!Number.isSafeInteger(funding) || funding < 0 || funding > 1e12
      ? 'Укажите сумму от 0 до 1 000 000 ORV.'
      : '')
  useEffect(() => {
    set(null)
    report('')
    if (invalid || old || unchanged) return
    let live = true
    const timer = setTimeout(() => {
      panel
        .read({ type: 'cloudQuote', change: { kind: 'deploy', spec, funding } })
        .then((q) => {
          if (live) set(q)
        })
        .catch((e) => {
          if (live) report(e.message)
        })
    }, 120)
    return () => {
      live = false
      clearTimeout(timer)
    }
  }, [spec, funding, invalid, old, unchanged, panel.read, nonce])
  const stale = old || (quote && quote.epoch !== (c?.epoch || 0))
  const low = quote && quote.amount > s.data.account.available
  const blocked =
    !quote ||
    invalid ||
    quote.amount !== funding ||
    quote.problem ||
    low ||
    stale ||
    busy ||
    s.pending ||
    panel.busy
  const title = c ? 'План изменений' : 'План развёртывания'
  const send = async () => {
    if (blocked) return
    wait(true)
    try {
      await propose(quote)
    } finally {
      wait(false)
    }
  }
  return (
    <>
      <Head title="План и бюджет" caption={title + ' · shop · Предварительный расчёт'}>
        <Btn icon={FileCodeIcon} href={route('deploy')}>
          Изменить YAML
        </Btn>
      </Head>
      {draft.note && <Notice>{draft.note}</Notice>}
      {unchanged && (
        <Notice title="Изменений нет" action={<Replay number={c.revision} />}>
          Ревизия {c.revision} уже принята. Повтор сохранит текущие аренды.
        </Notice>
      )}
      {stale && !unchanged && (
        <Notice
          tone="orange"
          title="Условия изменились"
          action={
            <Btn
              onClick={() => {
                edit({ ...draft, revision: c?.revision || 0 })
                refresh(nonce + 1)
              }}
            >
              Обновить план
            </Btn>
          }
        >
          Сверьте план с действующей ревизией.
        </Notice>
      )}
      {(invalid || problem) && <Notice tone="red">{invalid || problem}</Notice>}
      {spec && (
        <div className="cw-two cw-plan">
          <div className="rw-stack">
            <Block
              title="Изменения"
              extra={
                <Badge color="blue">
                  {unchanged ? 'Ревизия ' + c.revision : 'Ревизия ' + ((c?.revision || 0) + 1)}
                </Badge>
              }
            >
              <Deltas prior={c?.spec} spec={spec} />
            </Block>
            <Notice tone="orange" title="Класс приложения · Economy">
              Реплик API — {spec.replicas}. У PostgreSQL одна реплика. При отказе базы запросы магазина
              остановятся.
            </Notice>
            {!spec.check && (
              <Notice tone="orange">
                Без проверки с чтением БД доступность приложения останется неизвестной.
              </Notice>
            )}
            {!spec.browser && <Notice>Имя shop.orvion откроется только через резолвер Orvion.</Notice>}
            <Disclosure title="Что увидят участники">
              <p>
                Открыты ресурсы, размещение, предельные цены, статус и копии. Закрытые значения и текст YAML
                остаются у владельца. Комиссия модели равна нулю.
              </p>
            </Disclosure>
          </div>
          <div className="rw-stack">
            {quote ? (
              <PriceTable q={quote} spec={spec} c={c} />
            ) : unchanged ? (
              <Funds c={c} propose={propose} />
            ) : (
              !old && !problem && !invalid && <p role="status">Считаем план…</p>
            )}
            {!unchanged && (
              <Block title="Резерв в Desktop">
                <div className="rw-stack">
                  <label className="cw-field">
                    {c ? 'Добавить к резерву, ORV' : 'Зарезервировать, ORV'}
                    <input
                      inputMode="decimal"
                      disabled={old}
                      value={draft.reserve}
                      onChange={(e) => edit({ ...draft, reserve: e.target.value })}
                    />
                  </label>
                  {quote && (
                    <>
                      <Pairs
                        items={[
                          ['В кошельке', amount(s.data.account.available)],
                          ['Цена часа', amount(quote.price.hourly)],
                          ['Минимум для запуска', amount(quote.price.minimum)],
                          ['Предел периода', amount(spec.cap)],
                          ['Свободно после резерва на хранение', amount(quote.freeAfter)],
                          [
                            spec.cap >= quote.price.forecast ? 'Запас до лимита' : 'Сверх лимита',
                            amount(Math.abs(spec.cap - quote.price.forecast)),
                          ],
                          ...(quote.price.forecast > quote.amount + (c?.held || 0)
                            ? [
                                [
                                  'Не хватает в резерве на 30 дней',
                                  amount(quote.price.forecast - quote.amount - (c?.held || 0)),
                                ],
                              ]
                            : []),
                        ]}
                      />
                      {low && (
                        <Notice tone="red">
                          В кошельке не хватает {amount(quote.amount - s.data.account.available)}.
                        </Notice>
                      )}
                      {quote.problem && (
                        <Notice tone="red">
                          {quote.problem === 'funds'
                            ? 'Недостаточно резерва для запуска.'
                            : 'Предел периода слишком мал для запуска.'}{' '}
                          Не хватает{' '}
                          {amount(
                            quote.price.minimum -
                              (quote.problem === 'funds'
                                ? (c?.free || 0) + funding
                                : Math.max(0, spec.cap - (c?.periodUsed || 0))),
                          )}
                          .
                        </Notice>
                      )}
                      {!quote.problem &&
                        quote.price.forecast > Math.min(spec.cap, quote.amount + (c?.held || 0)) && (
                          <Notice tone="orange">
                            На 30 дней не хватает резерва или лимита. После остановки можно выгрузить данные.
                          </Notice>
                        )}
                    </>
                  )}
                  <Btn icon={DesktopIcon} disabled={!!blocked} kind="primary" onClick={send}>
                    {s.pending ? 'Ждём решения в Desktop' : 'Передать в Desktop'}
                  </Btn>
                  <small>Расчёт бесплатный. Резерв изменится только после подтверждения в Desktop.</small>
                </div>
              </Block>
            )}
          </div>
        </div>
      )}
    </>
  )
}
