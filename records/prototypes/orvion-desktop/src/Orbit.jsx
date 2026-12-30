import { useId } from 'react'
import { PlanetIcon } from '@phosphor-icons/react'

// A raised Orvion emblem with a milled edge. No image or font requests.
export function Orbit() {
  const name = useId().replaceAll(':', '')
  const paint = (id) => 'url(#' + name + id + ')'
  const gradient = (key, colors, x2 = 0, y2 = 1) => (
    <linearGradient id={name + key} x2={x2} y2={y2}>
      {colors.map((c, i) => (
        <stop key={i} offset={i / (colors.length - 1)} stopColor={c} />
      ))}
    </linearGradient>
  )
  const rim = Array.from({ length: 39 }, (_, i) => Math.PI * (0.04 + (0.92 * i) / 38))
  return (
    <svg className="orbit-coin" viewBox="0 0 352 250" fill="none" aria-hidden="true">
      <defs>
        {gradient('groove', [
          '#fff',
          '#82b8ff',
          '#3354e6',
          '#9abaff',
          '#2c53cf',
          '#063495',
          '#2f66fa',
          '#b3dcff',
        ])}
        {gradient('edge', ['#e6f7ff', '#6592fb', '#fff', '#6d9aff', '#2a51d7', '#b5d6ff'], 0.3, 1)}
        {gradient('main', ['#709dff', '#4280ff', '#2b58ea', '#123cb8'], 0.8, 1)}
        {gradient('relief', ['#ffffff', '#d7e7ff', '#a4bcff'], 0.25, 1)}
        {gradient('light', ['#fbffff', '#bad6ff', '#719dff', '#1339ad'], 0.2, 1)}
        <radialGradient id={name + 'ground'}>
          <stop stopColor="#2454cf" stopOpacity=".29" />
          <stop offset="1" stopColor="#4383f0" stopOpacity="0" />
        </radialGradient>
        <radialGradient id={name + 'gleam'} cx=".27" cy=".01" r=".98">
          <stop stopColor="white" stopOpacity=".43" />
          <stop offset=".55" stopColor="#719bff" stopOpacity="0" />
          <stop offset=".95" stopColor="#0036bf" stopOpacity=".18" />
          <stop offset="1" stopColor="#002ebc" stopOpacity=".42" />
        </radialGradient>
      </defs>
      <g className="orbit-art">
        <ellipse cx="192" cy="217" rx="107" ry="16" fill={paint('ground')} />
        <ellipse cx="172" cy="218" rx="72" ry="7" fill={paint('ground')} />
        <g transform="rotate(-27 180 125)" stroke="currentColor">
          <ellipse cx="180" cy="119" rx="178" ry="67" opacity=".28" />
          <ellipse cx="180" cy="119" rx="206" ry="86" opacity=".2" />
          <circle cx="53" cy="72" r="3.4" fill="#a4bcff" stroke="white" />
          <circle cx="335" cy="152" r="5" fill="#739eff" stroke="#e6f0ff" strokeWidth="2" />
        </g>
        <g transform="translate(186 119) rotate(18) skewY(3) scale(.855 1)">
          <path d="M-10 -87 H10 A87 87 0 0 1 10 87 H-10 Z" fill={paint('groove')} stroke="#4e76eb" />
          {rim.map((a) => (
            <path
              key={a}
              d={'M' + (Math.sin(a) * 87 + 8) + ' ' + Math.cos(a) * 87 + 'h-17'}
              stroke="#072698"
              strokeWidth="2.25"
              opacity=".35"
            />
          ))}
          {rim.map((a) => (
            <path
              key={a}
              d={'M' + (Math.sin(a + 0.025) * 87 + 8) + ' ' + Math.cos(a + 0.025) * 87 + 'h-17'}
              stroke="#ecffff"
              strokeWidth=".8"
              opacity=".55"
            />
          ))}
          <circle cx="11" r="87" stroke={paint('edge')} strokeWidth="2" />
          <g transform="translate(-9 0)">
            <circle r="87" fill={paint('edge')} stroke="#ecf7ff" strokeWidth="1.5" />
            <circle r="83.5" fill={paint('light')} stroke="#3a62e4" />
            <circle r="78" fill={paint('main')} stroke="#163ec4" strokeWidth="1.5" />
            <circle r="77.7" fill={paint('gleam')} />
            <circle r="75" stroke="#d8eaff" opacity=".45" />
            <g transform="rotate(-22)">
              <g transform="translate(-59 -54)">
                <PlanetIcon size={118} weight="fill" color="#173fb2" />
              </g>
              <g transform="translate(-61 -58)">
                <PlanetIcon size={118} weight="fill" color={paint('relief')} />
              </g>
            </g>
            <path
              d="M-67 -50A84 84 0 0 1 39 -74"
              stroke="white"
              strokeWidth="2"
              strokeLinecap="round"
              opacity=".85"
            />
          </g>
        </g>
        <g fill="currentColor">
          <path d="M76 76q0 11 10 11-10 0-10 11 0-11-10-11 10 0 10-11ZM273 165q1 13 13 13-12 0-13 13-1-13-13-13 12 0 13-13Z" />
          <circle cx="293" cy="93" r="2.6" />
          <circle cx="119" cy="199" r="2.8" />
        </g>
      </g>
    </svg>
  )
}
