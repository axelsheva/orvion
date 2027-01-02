import { createContext, useContext, useRef, useEffect, useLayoutEffect, useState, useId } from 'react'
import {
  XIcon,
  MagnifyingGlassIcon,
  CheckCircleIcon,
  InfoIcon,
  WarningCircleIcon,
  WarningIcon,
  CircleIcon,
  CaretDownIcon,
  CaretRightIcon,
  CaretLeftIcon,
  MinusIcon,
  PlusIcon,
  WalletIcon,
  ShieldCheckIcon,
  LockSimpleIcon,
  ArchiveBoxIcon,
  DownloadSimpleIcon,
  HourglassIcon,
} from '@phosphor-icons/react'
import {
  Chart,
  CategoryScale,
  LinearScale,
  PointElement,
  LineElement,
  LineController,
  BarElement,
  BarController,
  Filler,
  Tooltip,
} from 'chart.js'
import { orv, scenes, matchesFrame, frameCount } from './model.js'

Chart.register(
  CategoryScale,
  LinearScale,
  PointElement,
  LineElement,
  LineController,
  BarElement,
  BarController,
  Filler,
  Tooltip,
)
export const Session = createContext(null)
export const useSession = () => useContext(Session)
const pictures = import.meta.glob('./scenes/*.webp', { eager: true, query: '?url', import: 'default' })
export const picture = (scene) => pictures['./scenes/' + scene + '.webp']
export const routeOrder = (id) => '#/orders/' + id
export const routeCloud = '#/cloud'
export const routeOrders = '#/orders'

export function Btn({ children, icon: Icon, kind = '', className = '', ...rest }) {
  const Tag = rest.href ? 'a' : 'button'
  return (
    <Tag
      className={['btn', kind, className].join(' ')}
      {...(Tag === 'button' ? { type: 'button' } : {})}
      {...rest}
    >
      {Icon && <Icon size={18} weight="bold" />}
      {children}
    </Tag>
  )
}
export function IconBtn({ icon: Icon, label, className = '', size = 19, weight, ...rest }) {
  return (
    <button type="button" className={'icon-btn ' + className} title={label} aria-label={label} {...rest}>
      <Icon size={size} weight={weight} />
    </button>
  )
}

export function Badge({ value, children, color = 'grey', icon: Icon = CircleIcon }) {
  const [caption, tone] = value || [children, color]
  return (
    <span className={'badge ' + tone}>
      <Icon weight={Icon === CircleIcon ? 'fill' : 'regular'} size={Icon === CircleIcon ? 7 : 15} />
      {caption}
    </span>
  )
}

export function Notice({ tone = 'blue', title, children, action }) {
  const Icon = { orange: WarningIcon, red: WarningCircleIcon, green: CheckCircleIcon }[tone] || InfoIcon
  return (
    <div className={'notice ' + tone} role={tone === 'red' ? 'alert' : 'status'}>
      <Icon size={19} weight="bold" />
      <div>
        {title && <strong>{title}</strong>}
        {children}
      </div>
      {action}
    </div>
  )
}

export function Search({
  value,
  onChange,
  placeholder = 'Поиск',
  label = placeholder,
  type = 'text',
  className = '',
}) {
  return (
    <div className={'search ' + className}>
      <MagnifyingGlassIcon size={18} />
      <input
        aria-label={label}
        placeholder={placeholder}
        inputMode={type}
        value={value}
        onChange={(event) => onChange(event.target.value)}
      />
      {value && <IconBtn icon={XIcon} size={16} label="Очистить поиск" onClick={() => onChange('')} />}
    </div>
  )
}

export function Select({ className = '', children, label, ...rest }) {
  return (
    <div className={'select-wrap ' + className}>
      <select aria-label={label} {...rest}>
        {children}
      </select>
      <CaretDownIcon size={15} weight="bold" />
    </div>
  )
}

export function Stepper({ label, value, min, max, step = 1, onChange, suffix }) {
  return (
    <div className="stepper" role="group" aria-label={label}>
      <IconBtn
        icon={MinusIcon}
        label={'Уменьшить · ' + label}
        size={15}
        disabled={value <= min}
        onClick={() => onChange(Math.max(min, value - step))}
      />
      <output aria-live="polite">
        {value}
        {suffix && ' ' + suffix}
      </output>
      <IconBtn
        icon={PlusIcon}
        label={'Увеличить · ' + label}
        size={15}
        disabled={value >= max}
        onClick={() => onChange(Math.min(max, value + step))}
      />
    </div>
  )
}

export function Empty({ icon: Icon = ArchiveBoxIcon, title, children, action }) {
  return (
    <div className="empty">
      <Icon size={32} />
      <h3>{title}</h3>
      {children && <p>{children}</p>}
      {action}
    </div>
  )
}

export function Paginator({ page, total, limit = 8, setPage, unit = '' }) {
  if (!total) return null
  const end = Math.ceil(total / limit)
  const pages = [...new Set([1, page - 1, page, page + 1, end].filter((k) => k > 0 && k <= end))].sort(
    (a, b) => a - b,
  )
  return (
    <div className="pagination">
      <span>
        {end === 1 && unit === 'кадров'
          ? frameCount(total)
          : (page - 1) * limit + 1 + '–' + Math.min(page * limit, total) + ' из ' + total}
      </span>
      {end > 1 && (
        <div className="page-controls">
          <IconBtn
            icon={CaretLeftIcon}
            label="Предыдущая страница"
            disabled={page <= 1}
            onClick={() => setPage(page - 1)}
          />
          {pages.map((k, i) => (
            <span key={k}>
              {i > 0 && k - pages[i - 1] > 1 && <span className="gap-mark">…</span>}
              <button
                type="button"
                aria-current={page === k ? 'page' : undefined}
                aria-label={'Страница ' + k}
                onClick={() => setPage(k)}
              >
                {k}
              </button>
            </span>
          ))}
          <IconBtn
            icon={CaretRightIcon}
            label="Следующая страница"
            disabled={page >= end}
            onClick={() => setPage(page + 1)}
          />
        </div>
      )}
    </div>
  )
}

export function Modal({ title, eyebrow, close, children, footer, wide, className = '' }) {
  const ref = useRef(null)
  const id = useId()
  useLayoutEffect(() => {
    const node = ref.current
    node.showModal()
    return () => node.close()
  }, [])
  return (
    <dialog
      ref={ref}
      aria-labelledby={id}
      onCancel={(event) => {
        event.preventDefault()
        close()
      }}
      onClick={(event) => {
        if (event.target === ref.current) close()
      }}
      className={'modal ' + (wide ? 'wide-modal ' : '') + className}
    >
      <div className="modal-inner">
        <header>
          {eyebrow && <div className="eyebrow">{eyebrow}</div>}
          <h2 id={id}>{title}</h2>
          <IconBtn label="Закрыть окно" icon={XIcon} onClick={close} />
        </header>
        <div className="modal-body">{children}</div>
        {footer && <footer>{footer}</footer>}
      </div>
    </dialog>
  )
}

export function Pairs({ items, className = '' }) {
  return (
    <dl className={'pairs ' + className}>
      {items.map(([key, value]) => (
        <div key={key}>
          <dt>{key}</dt>
          <dd>{value}</dd>
        </div>
      ))}
    </dl>
  )
}

export function WalletReview({ request, close }) {
  const { connected } = useSession()
  const [busy, setBusy] = useState(false)
  const timer = useRef(null)
  useEffect(() => () => clearTimeout(timer.current), [])
  const confirm = () => {
    if (busy || !connected) return
    setBusy(true)
    timer.current = setTimeout(() => {
      close()
      request.accept()
    }, 420)
  }
  return (
    <Modal
      title={request.title}
      close={close}
      className="wallet-modal"
      eyebrow={
        <>
          <WalletIcon size={19} weight="duotone" /> Orvion Wallet · Демо
        </>
      }
      footer={
        <>
          <Btn onClick={close}>Отмена</Btn>
          <Btn
            icon={busy ? HourglassIcon : ShieldCheckIcon}
            kind="primary"
            disabled={busy || !connected}
            onClick={confirm}
          >
            {busy ? 'Подтверждаем…' : 'Подтвердить в демо'}
          </Btn>
        </>
      }
    >
      <p>Сверьте условия. В демо нет реальных переводов.</p>
      <Pairs items={request.items} />
      {request.warning && <Notice tone="orange">{request.warning}</Notice>}
      <div className="fine">
        <LockSimpleIcon size={17} /> Подтверждение действует только в этой вкладке.
      </div>
    </Modal>
  )
}

export function ReceiptDialog({ order, frame, close }) {
  const { updateOrder, notify, connected } = useSession()
  const selected = order.frames.filter((f) => matchesFrame(f, 'ready') && (!frame || frame === f.n))
  const download = () => {
    const ids = new Set(selected.map((f) => f.n))
    updateOrder(order.id, (o) => ({
      ...o,
      frames: o.frames.map((f) => (ids.has(f.n) ? { ...f, downloaded: true } : f)),
    }))
    notify('Кадры скачаны и сверены в демо · ' + selected.length)
    close()
  }
  return (
    <Modal
      title={frame ? 'Скачать кадр ' + frame + '?' : 'Скачать доступные кадры?'}
      eyebrow="Orvion Client · Демо"
      close={close}
      footer={
        <>
          <Btn onClick={close}>Отмена</Btn>
          <Btn
            icon={DownloadSimpleIcon}
            kind="primary"
            disabled={!selected.length || !connected}
            onClick={download}
          >
            Скачать в демо
          </Btn>
        </>
      }
    >
      <p>Клиент имитирует скачивание и сверку. Файлы на диске не изменятся.</p>
      <div className="media-info">
        <img src={picture(order.scene)} alt={scenes[order.scene]} />
        <div>
          <b>{order.title}</b>
          <span>
            {order.quality} · {frameCount(selected.length)}
          </span>
        </div>
      </div>
      <Pairs
        items={[
          [
            frame ? 'Номер' : 'Номера кадров',
            selected
              .map((f) => f.n)
              .slice(0, 16)
              .join(', ') + (selected.length > 16 ? '…' : ''),
          ],
          ['Списание', orv(0)],
        ]}
      />
    </Modal>
  )
}

export function Preview({ order, frame, close }) {
  return (
    <Modal
      title={order.title}
      eyebrow={frame ? 'Кадр ' + frame + ' · Пример изображения' : 'Пример сцены'}
      close={close}
      wide
      className="preview-modal"
      footer={
        <>
          <Btn onClick={close}>Закрыть</Btn>
          <Btn
            href={picture(order.scene)}
            download={order.scene + '.webp'}
            kind="primary"
            icon={DownloadSimpleIcon}
          >
            Сохранить образец
          </Btn>
        </>
      }
    >
      <img className="scene-preview" src={picture(order.scene)} alt={scenes[order.scene]} />
      <p className="note">Демо использует одно изображение для всех кадров сцены.</p>
    </Modal>
  )
}

export function Trend({ data, type = 'line', tone = 'blue', label, large = false, ticks = [], suffix = '' }) {
  const ref = useRef(null)
  const { dark } = useSession()
  const values = data.join(',')
  const labels = ticks.join(',')
  useEffect(() => {
    const canvas = ref.current
    const style = getComputedStyle(canvas)
    const ink = style.getPropertyValue('--' + tone).trim()
    const grid = style.getPropertyValue('--line').trim()
    const text = style.getPropertyValue('--soft').trim()
    const axis = { color: text, font: { family: 'Inter Variable', size: 11 }, maxTicksLimit: 5, maxRotation: 0 }
    const chart = new Chart(canvas, {
      type,
      data: {
        labels: ticks.length ? ticks : data.map((_, i) => data.length - i - 1 + ' ч назад'),
        datasets: [
          {
            data,
            label,
            backgroundColor: type === 'bar' ? ink : ink + '17',
            borderColor: ink,
            borderWidth: type === 'bar' ? 0 : 2,
            borderRadius: 2,
            fill: true,
            pointRadius: 0,
            pointHoverRadius: 3,
            tension: 0.33,
            barPercentage: 0.76,
            categoryPercentage: 0.96,
          },
        ],
      },
      options: {
        responsive: true,
        maintainAspectRatio: false,
        animation: false,
        interaction: { intersect: false, mode: 'index' },
        layout: { padding: { top: 4 } },
        plugins: {
          tooltip: {
            enabled: large,
            displayColors: false,
            callbacks: {
              label: (ctx) => label + ' · ' + ctx.parsed.y + suffix,
            },
          },
        },
        scales: {
          x: { display: large, grid: { display: false }, border: { display: false }, ticks: axis },
          y: {
            display: large,
            grid: { color: grid },
            border: { display: false },
            beginAtZero: large || type === 'bar',
            grace: '10%',
            ticks: { ...axis, callback: (n) => n + suffix },
          },
        },
      },
    })
    return () => chart.destroy()
  }, [values, labels, dark, large, label, tone, type, suffix])
  return (
    <div className={large ? 'trend large' : 'trend'}>
      <canvas ref={ref} role="img" aria-label={label + ' · ' + data.map((x) => x + suffix).join(', ')} />
    </div>
  )
}

export function Disclosure({ title, children, open = false }) {
  return (
    <details className="disclosure" open={open}>
      <summary>
        <span>{title}</span>
        <CaretDownIcon size={16} />
      </summary>
      <div>{children}</div>
    </details>
  )
}

export function PublicFields({ cloud = false }) {
  return (
    <Disclosure title="Что увидят другие участники">
      <p>
        {cloud
          ? 'Номера сервисов и томов, регионы, число реплик, ресурсы, цены, сроки и лимиты.'
          : 'Номер заказа, режим, число кадров, профиль, ставки, сроки, попытки, результаты проверок и споры.'}
      </p>
      <p>
        В журнал попадут права плательщика и получателей, суммы операций, комиссии и возвраты. По этим данным
        можно связать операции и оценить расходы.
      </p>
      <p>
        {cloud
          ? 'Панель не передаёт в журнал имена сервисов, секреты и строки журналов.'
          : 'В журнал не попадут файлы сцены и их имена. В режиме Public исполнитель и проверяющие видят входные данные.'}
      </p>
    </Disclosure>
  )
}
