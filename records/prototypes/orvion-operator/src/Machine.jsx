import { useId } from 'react'

const materials = {
  compute: ['#9FBDFF', '#4175FF', '#234CD8', '#182B72'],
  storage: ['#7FE8D7', '#1CC5AE', '#098777', '#07556F'],
  hosting: ['#D2B7FF', '#9875FF', '#7349DC', '#45249D'],
  validator: ['#FFE39C', '#FDB74B', '#DB7C17', '#863E0C'],
}

// Orthographic miniatures for the four roles. Instances use their own SVG paint IDs.
export function Machine({ role, large = false, muted = false }) {
  const id = useId().replaceAll(':', '')
  const c = muted ? ['#ccd4e2', '#a5b0c2', '#7a89a2', '#454e62'] : materials[role]
  const paint = (s) => 'url(#' + id + s + ')'
  const grad = (name, start, end, x = 1, y = 1) => (
    <linearGradient id={id + name} x1="0" y1="0" x2={x} y2={y}>
      <stop stopColor={start} />
      <stop offset="1" stopColor={end} />
    </linearGradient>
  )
  const rack = (y, h) => (
    <g transform={'translate(3 ' + y + ')'}>
      <path d="M0 8 17 0 55 7 39 16Z" fill={paint('top')} />
      <path d={'M39 16 55 7v' + h + 'l-16 9Z'} fill={paint('side')} />
      <path d={'M0 8l39 8v' + h + 'l-39 -8Z'} fill={paint('front')} />
      <path d="M1 8l37 7.6L54 7.2" stroke="white" strokeOpacity=".54" fill="none" />
      <path d={'M39 16v' + (h - 1)} stroke={c[3]} strokeOpacity=".33" />
      <g transform="matrix(1 .205 0 1 0 8)">
        <rect
          x="4"
          y="3"
          width={role === 'hosting' ? 19 : 27}
          height={h - 6}
          rx="1.5"
          fill={c[3]}
          opacity=".9"
        />
        <rect
          x="5"
          y="3.3"
          width={role === 'hosting' ? 17 : 25}
          height="1.2"
          rx=".45"
          fill="#061440"
          opacity=".43"
        />
        {role === 'hosting' &&
          [27, 30].map((x) => <circle key={x} cx={x} cy={h / 2} r="1" fill={c[0]} />)}
        <circle cx="34.2" cy={h / 2} r="1.55" fill="#c4fff2" />
      </g>
    </g>
  )
  return (
    <svg className={'machine' + (large ? ' large' : '')} viewBox="0 0 64 64" aria-hidden="true">
      <defs>
        {grad('top', '#f4f8ff', c[0])}
        {grad('front', c[0], c[1], 1, 0.25)}
        {grad('side', c[2], c[3], 0.18, 1)}
        {grad('face', c[1], c[2])}
        {grad('steel', '#465674', '#1c2a47')}
      </defs>
      <ellipse cx="32" cy="54" rx="27" ry="5" fill={c[3]} opacity=".08" />
      {role === 'compute' && (
        <g>
          <path d="M6 12 30 3 56 9 32 19Z" fill={paint('top')} />
          <path d="M32 19 56 9v40L32 60Z" fill={paint('side')} />
          <path d="M6 12 32 19v41L6 52Z" fill={paint('front')} />
          <path d="M7 12.7 32 19 55 9.5" stroke="#fff" strokeOpacity=".8" fill="none" />
          <path d="M35 22 53 14v32L35 54Z" fill={c[3]} opacity=".84" />
          {[17, 20, 23, 26, 29, 32, 35, 38].map((y) => (
            <path
              key={y}
              d={'M39 ' + (y + 8) + ' l10 -4.5'}
              stroke={c[1]}
              opacity=".67"
              strokeWidth="1.35"
            />
          ))}
          <g transform="matrix(1 .27 0 1 6 12)">
            <rect x="3" y="3" rx="2" width="20" height="34" fill={paint('steel')} />
            {[12, 28].map((y) => (
              <g key={y} transform={'translate(13 ' + y + ')'}>
                <circle r="7.1" fill="#0f2254" stroke={c[0]} strokeWidth="1.6" />
                {[0, 60, 120, 180, 240, 300].map((a) => (
                  <path
                    key={a}
                    d="M0 0Q-2 -3 .7 -5.7Q4 -5 .7 -.4Z"
                    transform={'rotate(' + a + ')'}
                    fill={c[1]}
                  />
                ))}
                <circle r="1.6" fill="#dff0ff" />
              </g>
            ))}
          </g>
        </g>
      )}
      {role === 'storage' && (
        <>
          {rack(32, 11)}
          {rack(19, 11)}
          {rack(6, 11)}
        </>
      )}
      {role === 'hosting' && (
        <>
          {rack(31, 12)}
          {rack(16, 12)}
          <path
            d="M22 25c-10-1-9-13 0-13 4-12 21-9 21 1 9 1 8 12 0 12Z"
            fill={paint('face')}
            stroke={c[0]}
            strokeWidth="2"
          />
          <path
            d="m27 17 4-4 4 4m-4-3v7"
            stroke="white"
            strokeWidth="2.4"
            fill="none"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        </>
      )}
      {role === 'validator' && (
        <g>
          <path d="M6 16 29 5 56 13 32 24Z" fill={paint('top')} />
          <path d="M32 24 56 13v32L32 57Z" fill={paint('side')} />
          <path d="M6 16 32 24v33L6 48Z" fill={paint('front')} />
          {[21, 26, 31, 36, 41].map((y) => (
            <path key={y} d={'M39 ' + (y + 6) + 'l12-6'} stroke={c[0]} opacity=".54" strokeWidth="2" />
          ))}
          <path
            d="M21 17C14 21 8 22 2 21v13c0 11 7 20 19 25 12-6 18-14 18-26V22c-7 0-11-1-18-5Z"
            fill={paint('face')}
            stroke="#fff0c3"
            strokeWidth="2.5"
            strokeLinejoin="round"
          />
          <path
            d="m11 36 7 7 12-14"
            stroke="#fff"
            strokeWidth="4"
            strokeLinecap="round"
            strokeLinejoin="round"
            fill="none"
          />
        </g>
      )}
    </svg>
  )
}
