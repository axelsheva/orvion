import { useEffect, useRef, useState } from 'react'
import {
  Chart,
  LineController,
  CategoryScale,
  LinearScale,
  PointElement,
  LineElement,
  Filler,
  Tooltip,
} from 'chart.js'
import { ArrowUpRightIcon, ArrowDownRightIcon, InfoIcon } from '@phosphor-icons/react'
import { orv, UNIT, states, stateOf, nodeWord, usage, usageName, roles } from './model.js'
import { Period, useUI, Tool } from './ui.jsx'
Chart.register(LineController, CategoryScale, LinearScale, PointElement, LineElement, Filler, Tooltip)

function Trend({ data }) {
  const canvas = useRef(null)
  const { dark, hours } = useUI()
  useEffect(() => {
    const css = getComputedStyle(document.documentElement)
    const color = (k) => css.getPropertyValue('--' + k).trim()
    const ink = color('soft'),
      blue = color('blue')
    const font = { family: "'Inter Variable',system-ui,sans-serif", size: 11 }
    const last = data.points.length - 1
    const max = Math.max(...data.points) / UNIT
    const unit = Math.pow(10, Math.floor(Math.log10(Math.max(max / 4, 0.000001))))
    const top = 4 * unit * Math.ceil(max / 4 / unit)
    const plot = new Chart(canvas.current, {
      type: 'line',
      data: {
        labels: data.labels,
        datasets: [
          {
            data: data.points.map((x) => x / UNIT),
            borderColor: blue,
            fill: true,
            borderWidth: 2.4,
            backgroundColor: (ctx) => {
              const { ctx: c, chartArea: r } = ctx.chart
              if (!r) return 'transparent'
              const grad = c.createLinearGradient(0, r.top, 0, r.bottom)
              grad.addColorStop(0, dark ? '#5988ff65' : '#487cff47')
              grad.addColorStop(1, dark ? '#5988ff04' : '#487cff03')
              return grad
            },
            pointRadius: (c) => (c.dataIndex === last ? 3.8 : 0),
            pointBorderWidth: (c) => (c.dataIndex === last ? 2 : 0),
            pointBackgroundColor: blue,
            pointBorderColor: color('surface'),
            pointHoverRadius: 5,
            pointHoverBorderWidth: 2,
            tension: 0.36,
            cubicInterpolationMode: 'monotone',
            clip: 7,
          },
        ],
      },
      options: {
        responsive: true,
        maintainAspectRatio: false,
        animation: false,
        layout: { padding: { top: 7, right: 9 } },
        interaction: { mode: 'index', intersect: false },
        scales: {
          x: {
            grid: { display: false },
            border: { display: false },
            ticks: {
              autoSkip: false,
              maxRotation: 0,
              minRotation: 0,
              padding: 5,
              align: 'inner',
              font,
              color: ink,
              callback: function (v, i) {
                const count = this.chart.width < 370 ? 4 : hours === 720 ? 6 : hours === 168 ? 8 : 6
                for (let x = 0; x < count; x++) {
                  if (i === Math.round((x * last) / (count - 1))) return data.labels[i]
                }
                return ''
              },
            },
          },
          y: {
            beginAtZero: true,
            max: top,
            border: { display: false, dash: [4, 4] },
            grid: { color: color('line'), drawTicks: false },
            ticks: {
              count: 5,
              maxTicksLimit: 5,
              font,
              color: ink,
              padding: 7,
              callback: (v) =>
                Number(v.toPrecision(2)).toLocaleString('ru-RU', { maximumFractionDigits: 6 }),
            },
          },
        },
        plugins: {
          tooltip: {
            backgroundColor: dark ? '#334155' : '#17233d',
            bodyFont: { ...font, size: 13, weight: '600' },
            titleFont: font,
            padding: 11,
            cornerRadius: 8,
            displayColors: false,
            callbacks: {
              title: (t) => data.labelsFull[t[0].dataIndex] + ' UTC',
              label: (t) => orv(data.points[t.dataIndex]) + ' ORV',
            },
          },
        },
      },
      plugins: [
        {
          id: 'cursor',
          beforeDatasetsDraw: (chart) => {
            const active = chart.getActiveElements()
            if (!active.length) return
            const c = chart.ctx,
              x = active[0].element.x
            c.save()
            c.strokeStyle = blue
            c.globalAlpha = 0.5
            c.setLineDash([4, 3])
            c.beginPath()
            c.moveTo(x, chart.chartArea.top)
            c.lineTo(x, chart.chartArea.bottom)
            c.stroke()
            c.restore()
          },
        },
      ],
    })
    return () => plot.destroy()
  }, [data, dark, hours])
  return (
    <div className="plot">
      <canvas
        ref={canvas}
        role="img"
        aria-label={'Начисления по интервалам, всего ' + orv(data.total) + ' ORV'}
      />
    </div>
  )
}
export function Income({ data }) {
  const { hours, open } = useUI()
  const rate = data.before ? (data.total / data.before - 1) * 100 : 0
  const Arrow = rate < 0 ? ArrowDownRightIcon : ArrowUpRightIcon
  return (
    <section className="panel income">
      <header>
        <div className="flex">
          <h2>Начислено</h2>
          <Tool
            label="Как считаются начисления"
            icon={InfoIcon}
            size={16}
            onClick={() => open('explain')}
          />
        </div>
        <Period />
      </header>
      <div className="money-head">
        <a href="#/earnings" title="Открыть начисления">
          {orv(data.total)} <span>ORV</span>
        </a>
        {data.before > 0 && (
          <button
            className={'change ' + (rate < 0 ? 'down' : '')}
            onClick={() => open('explain')}
            title="К предыдущему периоду"
          >
            <Arrow size={15} weight="bold" />
            {Math.abs(rate).toFixed(1).replace('.', ',')} %
          </button>
        )}
      </div>
      {data.total ? (
        <Trend data={data} />
      ) : (
        <div className="blank-chart">
          <p>Нет начислений за выбранный период.</p>
        </div>
      )}
    </section>
  )
}
export function Ring({ nodes, selected = '', choose }) {
  const [over, setOver] = useState(null)
  const segments = Object.entries(states)
    .map(([key, meta]) => ({ key, ...meta, count: nodes.filter((n) => stateOf(n) === key).length }))
    .filter((s) => s.count)
  const focus = segments.find((s) => s.key === (over || selected))
  const total = nodes.length
  const online = nodes.filter((n) => !n.offline).length
  let start = 0
  return (
    <section className="panel ring">
      <header>
        <h2>Состояние узлов</h2>
        <small>
          {online} из {total} в сети
        </small>
      </header>
      <div className="ring-content">
        <div className="donut">
          <svg viewBox="0 0 138 138" aria-hidden="true">
            <circle r="57" cx="69" cy="69" fill="none" stroke="var(--wash)" strokeWidth="15" />
            {segments.map((s) => {
              const sweep = (s.count / total) * 100,
                gap = segments.length > 1 ? 1 : 0,
                offset = -start
              start += sweep
              return (
                <circle
                  key={s.key}
                  r="57"
                  cx="69"
                  cy="69"
                  fill="none"
                  transform="rotate(-90 69 69)"
                  pathLength="100"
                  stroke={'var(--' + s.color + ')'}
                  strokeWidth={focus?.key === s.key ? 18 : 15}
                  strokeOpacity={!focus || focus.key === s.key ? 1 : 0.45}
                  strokeDasharray={sweep - gap + ' ' + (100 - sweep + gap)}
                  strokeDashoffset={offset}
                  onMouseEnter={() => setOver(s.key)}
                  onMouseLeave={() => setOver(null)}
                  onClick={() => choose(s.key)}
                />
              )
            })}
          </svg>
          <div>
            <b>{focus?.count ?? total}</b>
            <small>{nodeWord(focus?.count ?? total)}</small>
          </div>
        </div>
        <div className="legend">
          {segments.map((s) => (
            <button
              key={s.key}
              onMouseEnter={() => setOver(s.key)}
              onMouseLeave={() => setOver(null)}
              aria-pressed={s.key === selected}
              onClick={() => choose(s.key)}
              title={'Фильтр по состоянию «' + s.text + '»'}
            >
              <i style={{ background: 'var(--' + s.color + ')' }} />
              {s.text}
              <b>{s.count}</b>
            </button>
          ))}
        </div>
      </div>
    </section>
  )
}

export function Utilization({ node: n }) {
  const value = usage(n)
  if (value == null) return <span className="muted">Нет данных</span>
  const seed = n.id.charCodeAt(0) * 7 + n.id.length
  const color = value >= 90 ? 'orange' : roles[n.role].hue
  const points = Array.from({ length: 30 }, (_, i) => {
    const y =
      value === 0
        ? 1
        : value +
          (i === 29
            ? 0
            : (Math.sin(i * 0.64 + seed * 0.72) * 8 +
                Math.cos(i * 1.92 - seed) * 11 +
                Math.sin(i * 2.4 + seed * 2) * 5) *
              (n.role === 'storage' ? 0.23 : 1))
    return [i * 3 + 1, 27 - Math.min(100, Math.max(0, y)) * 0.24].join(',')
  }).join(' ')
  return (
    <div className={'usage ' + color} title={usageName(n) + ' · ' + value + ' %'}>
      <svg viewBox="0 0 89 30" aria-hidden="true">
        <polygon points={'1,29 ' + points + ' 88,29'} fill="currentColor" opacity=".10" />
        <polyline
          points={points}
          fill="none"
          stroke="currentColor"
          strokeWidth="1.65"
          strokeLinejoin="round"
          strokeLinecap="round"
        />
      </svg>
      <span>
        {value} %<small>{usageName(n)}</small>
      </span>
    </div>
  )
}
