import { parseDocument, stringify, visit, isAlias, isScalar } from 'yaml'
import { crc32 } from '../render/archive.js'
import { toMicros } from '../render/domain.js'

export const MAX_BYTES = 32768
export const areas = { north: 'Север', west: 'Запад', east: 'Восток' }
export const example = {
  replicas: 3,
  image: 1,
  apiRate: 30000,
  cpu: 500,
  memory: 512,
  dbCpu: 1000,
  dbMemory: 2048,
  regions: Object.keys(areas),
  disk: 20,
  port: 3000,
  browser: true,
  check: true,
  startExtra: 0,
  cap: 120_000_000,
}
export const names = ['PostgreSQL 16', 'NestJS 1.0', 'NestJS 1.1']
export const images = ['postgres', 'nest-api', 'nest-api'].map(
  (name, i) => 'registry.example/' + name + '@sha256:' + ['b5', 'c7', 'a4'][i].repeat(32),
)
export const orv = (micro) => Number(micro / 1e6).toLocaleString('ru-RU', { maximumFractionDigits: 6 })
export const amount = (micro) => orv(micro) + ' ORV'
export const inputValue = (micro) => String(micro / 1e6)

export function manifest(s) {
  const fixed = { mode: 'public', networks: ['private'] }
  const health = { path: '/health', interval_seconds: 10 }
  return stringify(
    {
      version: 1,
      name: 'shop',
      budget: { max_orv: inputValue(s.cap), period_days: 30 },
      networks: ['private'],
      ...(s.check ? { check: { service: 'api', path: '/ready' } } : {}),
      services: {
        api: {
          image: images[s.image],
          tier: 'standard',
          replicas: s.replicas,
          cpu_millis: s.cpu,
          memory_mib: s.memory,
          ...fixed,
          regions: s.regions,
          endpoint: { name: 'shop.orvion', port: s.port, browser: s.browser },
          start_extra: s.startExtra,
          health,
          secrets: ['db_url'],
        },
        db: {
          image: images[0],
          tier: 'economy',
          replicas: 1,
          cpu_millis: s.dbCpu,
          memory_mib: s.dbMemory,
          ...fixed,
          regions: s.regions,
          volume: { name: 'data', size_gib: s.disk, mount: '/var/lib/postgresql/data' },
          health,
          secrets: ['db_password'],
        },
      },
    },
    { aliasDuplicateObjects: false, lineWidth: 0, collectionStyle: 'block', singleQuote: false },
  )
}

export async function decodeFile(file) {
  if (file.size > MAX_BYTES) throw new Error('Файл превышает 32 КиБ.')
  const bytes = await file.arrayBuffer()
  try {
    return new TextDecoder('utf-8', { fatal: true }).decode(bytes)
  } catch {
    throw new Error('Выберите файл YAML в кодировке UTF-8.')
  }
}

const fail = (field, why) => {
  throw new Error(field + ' · ' + why)
}
const keys = (o, allowed, path) => {
  if (!o || typeof o !== 'object' || Array.isArray(o)) fail(path, 'Ожидается раздел YAML.')
  if (Object.keys(o).some((key) => !allowed.includes(key)))
    fail(path, 'Неизвестное поле. Сверьте с примером shop.')
}
const same = (field, v, expected) => {
  if (JSON.stringify(v) !== JSON.stringify(expected))
    fail(field, 'Профиль shop допускает только ' + JSON.stringify(expected) + '.')
}
const int = (field, v, min, max) => {
  if (!Number.isInteger(v) || v < min || v > max)
    fail(field, 'Укажите целое число от ' + min + ' до ' + max + '.')
  return v
}

function decode(text) {
  if (new TextEncoder().encode(text).length > MAX_BYTES) fail('YAML', 'Максимум 32 КиБ.')
  let doc
  try {
    doc = parseDocument(text, { strict: true, uniqueKeys: true, prettyErrors: false })
  } catch {
    fail('YAML', 'Не удалось разобрать документ. Проверьте вложенность.')
  }
  const issue = doc.errors[0] || doc.warnings[0]
  if (issue) {
    const line = text.slice(0, issue.pos?.[0] ?? 0).split('\n').length
    fail(
      'Строка ' + line,
      issue.code === 'DUPLICATE_KEY' ? 'Поле повторяется.' : 'Проверьте формат YAML и отступы.',
    )
  }
  visit(doc, (_, node, path) => {
    if (path.length > 16 || isAlias(node) || node?.anchor || node?.tag)
      fail('YAML', 'Исключите ссылки, якоря, теги и лишние уровни.')
    if (node?.key && (!isScalar(node.key) || typeof node.key.value !== 'string'))
      fail('YAML', 'Имя поля должно быть строкой.')
  })
  return doc.toJS({ maxAliasCount: 0 })
}

export function readShop(text, apiRate = example.apiRate) {
  const o = decode(text)
  keys(o, ['version', 'name', 'budget', 'services', 'networks', 'check'], 'Документ')
  same('version', o.version, 1)
  same('name', o.name, 'shop')
  same('networks', o.networks, ['private'])
  keys(o.budget, ['max_orv', 'period_days'], 'budget')
  same('budget.period_days', o.budget.period_days, 30)
  const limit = o.budget.max_orv
  const cap = toMicros(limit)
  if (typeof limit !== 'string' || !/^\d{1,7}(\.\d{1,6})?$/.test(limit) || !(cap > 0 && cap <= 1e12))
    fail('budget.max_orv', 'Укажите положительную строку в ORV до 1 000 000 с точностью до шести знаков.')
  if (o.check !== undefined) {
    keys(o.check, ['service', 'path'], 'check')
    same('check.service', o.check.service, 'api')
    same('check.path', o.check.path, '/ready')
  }
  keys(o.services, ['api', 'db'], 'services')
  const { api, db } = o.services
  for (const [name, s] of Object.entries({ api, db })) {
    const prefix = 'services.' + name
    const extra = name === 'api' ? ['start_extra', 'endpoint'] : ['volume']
    keys(
      s,
      [
        'image',
        'tier',
        'replicas',
        'cpu_millis',
        'memory_mib',
        'regions',
        'mode',
        'networks',
        'health',
        'secrets',
        ...extra,
      ],
      prefix,
    )
    same(prefix + '.mode', s.mode, 'public')
    same(prefix + '.tier', s.tier, name === 'api' ? 'standard' : 'economy')
    same(prefix + '.networks', s.networks, ['private'])
    same(prefix + '.secrets', s.secrets, [name === 'api' ? 'db_url' : 'db_password'])
    keys(s.health, ['path', 'interval_seconds'], prefix + '.health')
    same(prefix + '.health.path', s.health.path, '/health')
    same(prefix + '.health.interval_seconds', s.health.interval_seconds, 10)
    int(prefix + '.cpu_millis', s.cpu_millis, 1, 8000)
    int(prefix + '.memory_mib', s.memory_mib, 1, 32768)
  }
  const image = images.indexOf(api.image)
  if (image < 1 || db.image !== images[0])
    fail('image', 'Нужен тестовый образ из примера с полным digest sha256.')
  const regions = api.regions === undefined ? example.regions : api.regions
  if (
    !Array.isArray(regions) ||
    !regions.length ||
    new Set(regions).size !== regions.length ||
    !regions.every((region) => typeof region === 'string' && Object.hasOwn(areas, region))
  )
    fail('api.regions', 'Выберите неповторяющиеся регионы north, west или east.')
  same('db.regions', db.regions === undefined ? example.regions : db.regions, regions)
  keys(api.endpoint, ['name', 'port', 'browser'], 'api.endpoint')
  same('api.endpoint.name', api.endpoint.name, 'shop.orvion')
  if (api.endpoint.browser !== undefined && typeof api.endpoint.browser !== 'boolean')
    fail('browser', 'Укажите true или false.')
  same('db.replicas', db.replicas, 1)
  keys(db.volume, ['name', 'mount', 'size_gib'], 'db.volume')
  same('db.volume.name', db.volume.name, 'data')
  same('db.volume.mount', db.volume.mount, '/var/lib/postgresql/data')
  return {
    replicas: int('api.replicas', api.replicas, 3, 5),
    image,
    apiRate,
    cpu: api.cpu_millis,
    memory: api.memory_mib,
    dbCpu: db.cpu_millis,
    dbMemory: db.memory_mib,
    regions,
    disk: int('db.volume.size_gib', db.volume.size_gib, 1, 1024),
    port: int('api.endpoint.port', api.endpoint.port, 1, 65535),
    browser: api.endpoint.browser ?? false,
    check: o.check !== undefined,
    startExtra: int('api.start_extra', api.start_extra === undefined ? 0 : api.start_extra, 0, 86400),
    cap,
  }
}

export function checkExport({ payload, crc32: checksum }, c) {
  if (crc32(new TextEncoder().encode(payload)).toString(16).padStart(8, '0') !== checksum)
    fail('Ошибка проверки', 'Контрольная сумма не совпадает. Повторите выгрузку.')
  const data = JSON.parse(payload)
  if (
    !data.mock ||
    data.app !== 'shop' ||
    data.volume !== 'data' ||
    data.checkpoint !== c.writes ||
    data.generation !== c.generation
  )
    fail('Состояние изменилось', 'Сверьте точку восстановления.')
  return data
}
