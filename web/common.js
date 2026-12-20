export const $ = (selector, root = document) => root.querySelector(selector)
export const $$ = (selector, root = document) => [...root.querySelectorAll(selector)]
export const state = { home: null, book: null, page: 'match', actor: localStorage.facetActor || '' }
export const MAX = 18446744073709551615n
export const esc = (value) =>
  String(value ?? '').replace(
    /[&<>"']/g,
    (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c],
  )
export const fmt = (n) => BigInt(n).toLocaleString('ja-JP')
export const yen = (n) => '¥' + fmt(n)
export const total = (rows, field) => rows.reduce((n, row) => n + BigInt(row[field]), 0n)
export const delta = (row) => BigInt(row.paid) - BigInt(row.due)
export const amount = (value, name = '金額') => {
  const text = String(value).trim()
  if (!/^\d+$/.test(text) || BigInt(text) > MAX)
    throw Error(name + 'は0〜' + fmt(MAX) + 'の整数で入力してください。')
  return BigInt(text)
}

// Older browsers round u64 before invoking a JSON reviver. Quote only unquoted integers.
const nativeNumbers =
  typeof JSON.rawJSON === 'function' && JSON.parse('0', (_, v, context) => context?.source) === '0'
const jsonToken = /"(?:[^"\\]|\\.)*"|-?(?:0|[1-9]\d*)(?:\.\d+)?(?:[eE][+-]?\d+)?/g
export function parse(text) {
  const prefix = nativeNumbers ? '' : crypto.randomUUID()
  if (!nativeNumbers) {
    text = text.replace(jsonToken, (token) =>
      /^-?\d{16,}$/.test(token) ? '"' + prefix + token + '"' : token,
    )
  }
  return JSON.parse(text, (_, v, context) => {
    if (prefix && typeof v === 'string' && v.startsWith(prefix)) return BigInt(v.slice(prefix.length))
    if (typeof v !== 'number' || Number.isSafeInteger(v)) return v
    if (!context?.source || !/^-?\d+$/.test(context.source))
      throw Error('金額と版番号は整数で指定してください。')
    return BigInt(context.source)
  })
}
export function encode(value, pretty = false) {
  const prefix = nativeNumbers ? '' : crypto.randomUUID()
  const text = JSON.stringify(
    value,
    (_, v) => {
      if (typeof v !== 'bigint') return v
      return nativeNumbers ? JSON.rawJSON(v.toString()) : prefix + v
    },
    pretty ? 2 : 0,
  )
  return nativeNumbers ? text : text.replace(new RegExp('"' + prefix + '(-?[0-9]+)"', 'g'), '$1')
}

const paths = {
  panel: 'M5 4h14a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2ZM10 4v16',
  sun: 'M16 12a4 4 0 1 1-8 0 4 4 0 0 1 8 0ZM12 2v2m0 16v2M2 12h2m16 0h2M5 5l1.5 1.5m11 11L19 19M5 19l1.5-1.5m11-11L19 5',
  moon: 'M20 14.5A9 9 0 0 1 9.5 4 8.7 8.7 0 1 0 20 14.5Z',
  switch: 'm7 9 5-5 5 5M7 15l5 5 5-5',
  keyboard:
    'M4 5h16a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2ZM6 9h.1M10 9h.1M14 9h.1M18 9h.1M6 12h.1M10 12h.1M14 12h.1M18 12h.1M8 15h8',
  external: 'M6 18 18 6M7 6h11v11',
  data: 'M3 5h18v14H3z M3 10h18 M3 15h18 M10 5v14',
  match: 'M3 7h17m-4-4 4 4-4 4M21 17H4m4-4-4 4 4 4',
  groups: 'M4 19h16M5 15v-5m7 5V4m7 11V7',
  rules: 'M3 6h7m4 0h7M3 12h12m4 0h2M3 18h3m4 0h11M10 4v4m5 2v4M6 16v4',
  report: 'M6 3h8l5 5v13H5V3z M14 3v5h5M9 12h6M9 16h6',
  history: 'M3 11a9 9 0 1 1 2 7M3 5v6h6m3-4v6l3 2',
  archive: 'M3 4h18v4H3zM5 8v12h14V8M10 12h4',
  help: 'M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0ZM9.5 9a2.5 2.5 0 1 1 4 2c-1 .7-1.5 1.1-1.5 2.5M12 17h.01',
  book: 'M5 3h14v18H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2ZM3 19a2 2 0 0 1 2-2h14M8 7h7',
  plus: 'M12 5v14M5 12h14',
  minus: 'M5 12h14',
  down: 'm6 9 6 6 6-6',
  up: 'm6 15 6-6 6 6',
  right: 'm9 5 7 7-7 7',
  left: 'm15 5-7 7 7 7',
  arrow: 'M4 12h16m-6-6 6 6-6 6',
  check: 'm5 12 4 4L19 6',
  done: 'M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0Zm-13 0 3 3 5-6',
  search: 'M18 10.5a7.5 7.5 0 1 1-15 0 7.5 7.5 0 0 1 15 0ZM16 16l5 5',
  refresh: 'M20 10a8 8 0 0 0-14-3L3 10m0-5v5h5M4 14a8 8 0 0 0 14 3l3-3m0 5v-5h-5',
  user: 'M16 8a4 4 0 1 1-8 0 4 4 0 1 1 8 0ZM4.5 20a7.5 6 0 0 1 15 0',
  x: 'M6 6l12 12M18 6 6 18',
  more: 'M5 12h.1M12 12h.1M19 12h.1',
  alert: 'M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0ZM12 7v6m0 4h.01',
  split: 'M5 5v4a3 3 0 0 0 3 3h8a3 3 0 0 1 3 3v4M5 19v-4a3 3 0 0 1 3-3h8a3 3 0 0 0 3-3V5',
  stack: 'm3 7 9-4 9 4-9 4ZM3 12l9 4 9-4M3 17l9 4 9-4',
  lock: 'M5 10h14v11H5zM8 10V7a4 4 0 0 1 8 0v3m-4 5v2',
  shield: 'm12 3 8 3v6q0 6-8 10-8-4-8-10V6zM8 12l3 3 5-6',
  download: 'M12 3v12m-5-5 5 5 5-5M4 16v4h16v-4',
  upload: 'M12 15V3m-5 5 5-5 5 5M4 16v4h16v-4',
  undo: 'M4 10h10a6 6 0 0 1 0 12M10 4l-6 6 6 6',
  edit: 'm4 16 12-12 4 4L8 20H4zm10-10 4 4',
  trash: 'M3 6h18M9 6V3h6v3M6 6l1 15h10l1-15M10 10v7m4-7v7',
  print: 'M6 8V3h12v5M6 17H3V8h18v9h-3M6 14h12v7H6ZM17 11h1',
  menu: 'M3 6h18M3 12h18M3 18h18',
  copy: 'M9 9h12v12H9zM15 6V3H3v12h3',
  inbox: 'M4 4h16l2 10v6H2v-6zM2 14h6l2 3h4l2-3h6',
  link: 'M10 13a4 4 0 0 0 6 0l4-4a4 4 0 0 0-6-6l-2 2M14 11a4 4 0 0 0-6 0l-4 4a4 4 0 0 0 6 6l2-2',
}
export const icon = (name, size = 18) =>
  `<svg aria-hidden="true" width="${size}" height="${size}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="${paths[name]}"/></svg>`
export const button = (action, label, glyph, kind = '', extra = '') =>
  `<button type="button" class="btn ${kind}" data-action="${action}" ${extra}>${glyph ? icon(glyph, 16) : ''}${esc(label)}</button>`
export const tool = (action, label, glyph, extra = '') =>
  `<button type="button" class="tool" aria-label="${esc(label)}" title="${esc(label)}" data-action="${action}" ${extra}>${icon(glyph, 17)}</button>`
export const option = (key, name, value) =>
  `<option value="${esc(key)}"${String(key) === String(value) ? ' selected' : ''}>${esc(name)}</option>`
export const field = (label, control) => `<label class="field"><span>${esc(label)}</span>${control}</label>`
export const heading = (title, tools = '') =>
  `<div class="heading"><h1>${esc(title)}</h1><div class="actions">${tools}</div></div>`
export const empty = (text) => `<div class="empty">${icon('inbox', 28)}<p>${esc(text)}</p></div>`
export const tag = (text, tone = '', glyph = '') =>
  `<span class="tag ${tone}">${glyph ? icon(glyph, 14) : ''}${esc(text)}</span>`
export const approval = (yes) => (yes ? tag('必要', 'orange') : tag('不要', 'neutral'))
export const when = (ms) =>
  ms == null ? '記録なし' : new Date(Number(ms)).toLocaleString('ja-JP', { hour12: false })
export const range = (row) =>
  row.through_yen == MAX
    ? fmt(row.from_yen) + '円以上'
    : row.through_yen == row.from_yen
      ? fmt(row.from_yen) + '円'
      : fmt(row.from_yen) + '〜' + fmt(row.through_yen) + '円'

let toastTimer
export function notify(text, error = false) {
  const toast = $('#toast')
  clearTimeout(toastTimer)
  toast.className = error ? 'error' : ''
  toast.innerHTML =
    icon(error ? 'alert' : 'done') + '<span>' + esc(text) + '</span>' + tool('dismiss', '閉じる', 'x')
  toast.hidden = false
  toastTimer = setTimeout(
    () => {
      toast.hidden = true
    },
    error ? 13000 : 4500,
  )
}
export function fail(error) {
  const message = error.message || String(error)
  const box = $('#dialog[open] .feedback') || $('#sheet-detail[open] .feedback')
  if (box) {
    box.textContent = message
    box.hidden = false
    box.scrollIntoView({ block: 'nearest' })
  } else notify(message, true)
}

let onConfirm
export function modal(title, body, submit = '', callback, kind = 'primary') {
  const dialog = $('#dialog')
  onConfirm = callback
  dialog.innerHTML = `<form id="dialog-form"><div class="dialog-head"><h2 id="dialog-title">${esc(title)}</h2>${tool('close', '閉じる', 'x')}</div>
    <div class="dialog-body">${body}<div class="feedback" role="alert" hidden></div></div>
    <div class="dialog-foot">${button('close', submit ? 'キャンセル' : '閉じる')}${submit ? `<button class="btn ${kind}" type="submit">${esc(submit)}</button>` : ''}</div></form>`
  dialog.showModal()
}
export function close() {
  $('#dialog').close()
}
$('#dialog').addEventListener('submit', async (event) => {
  event.preventDefault()
  if (!onConfirm || event.submitter?.disabled) return
  if (event.submitter) event.submitter.disabled = true
  $('#dialog .feedback').hidden = true
  try {
    await onConfirm(new FormData(event.target))
    if (event.target.isConnected) close()
  } catch (error) {
    if (event.target.isConnected) fail(error)
    else notify(error.message, true)
  } finally {
    if (event.submitter) event.submitter.disabled = false
  }
})

function describe(reason) {
  if (reason.startsWith('starting z3:'))
    return 'Z3 を起動できません。z3 コマンドを利用できる状態で Facet を起動してください。'
  if (reason.includes('inconclusive z3 response') || reason.startsWith('z3 exited'))
    return 'Z3 が検証を完了できませんでした。しばらく待ってから再検証してください。'
  if (reason.includes('duplicate sale id:') || reason.includes('duplicate payment id:'))
    return (
      'ID の重複があります。売上と入金それぞれで ID を一意にしてください。 ' + reason.split('id: ').at(-1)
    )
  if (reason.includes('id and group must be nonblank'))
    return '空欄の ID または取引先があります。元の表と列の指定を確認してください。'
  if (reason.startsWith('more than 100 candidates for payment '))
    return '入金 ' + reason.split('payment ')[1] + ' の候補が100件を超えます。対象売上を絞ってください。'
  return reason
    .replace(/^step (\d+): /, '手順 $1　')
    .replace(/unknown column (.+)/, '列 $1 がありません。手順の列名を確認してください。')
    .replace(/duplicate column (.+)/, '列 $1 が重複しています。列名を変更してください。')
    .replace('append requires the same column names', '縦に追加する表の列名をそろえてください。')
    .replace(
      'pivot requires distinct key, attribute and value columns',
      'キー・属性・値には別々の列を選んでください。',
    )
    .replace(
      /row (\d+), column (.+): expected an i64/,
      'データ $1 行目の $2 は整数が必要です。「円表記を整数に変換」を先に試してください。',
    )
}

async function request(path, body, contentType) {
  let result
  try {
    result = await fetch(path, {
      method: 'POST',
      headers: { 'Content-Type': contentType, 'X-Facet': 'studio' },
      body,
    })
  } catch {
    throw Error(
      'Facet に接続できません。起動したターミナルを確認し、最新版を読み込んで保存状態を確認してください。',
    )
  }
  if (!result.ok) {
    const reason = await result.text()
    if (result.status === 409)
      throw Error('別の操作で台帳が更新されました。「最新版を読み込む」で現在の状態を確認してください。')
    if (result.status === 413) throw Error('ファイルが大きすぎます。データを分割してください。')
    throw Error(describe(reason) || '処理を完了できませんでした。')
  }
  return result
}
const post = (op, params) => request('/api', encode({ op, ...params }), 'application/json')
export const api = async (op, params = {}) => parse(await (await post(op, params)).text())
export async function importFile(file) {
  const ext = file.name.split('.').pop().toLowerCase()
  if (file.size > 8 * 1024 * 1024) throw Error('ファイルは8 MiBまでです。')
  return parse(
    await (await request('/import/' + encodeURIComponent(ext), file, 'application/octet-stream')).text(),
  )
}
export function save(blob, name) {
  const link = document.createElement('a')
  link.href = URL.createObjectURL(blob)
  link.download = name.replace(/[\\/:*?"<>|]/g, '_')
  link.click()
  setTimeout(() => URL.revokeObjectURL(link.href), 30000)
}
export const download = async (op, params, name) => save(await (await post(op, params)).blob(), name)
export const saveJSON = (value, name) =>
  save(new Blob([encode(value, true)], { type: 'application/json' }), name)
export async function readJSON(file) {
  if (!file || !file.size) throw Error('JSON ファイルを選択してください。')
  if (file.size > 64 * 1024 * 1024) throw Error('JSON は64 MiBまでです。')
  try {
    return parse(await file.text())
  } catch (error) {
    throw Error('JSON を読み込めません。' + error.message)
  }
}
export const revision = () => ({ id: state.book.id, revision: state.book.view.revision })
export const historical = () => state.book.view.revision !== state.book.latest
export const reducedMotion = matchMedia('(prefers-reduced-motion: reduce)')
export function transition(el, frames, duration = 180) {
  if (!reducedMotion.matches && el?.animate)
    el.animate(frames, { duration, easing: 'cubic-bezier(.2,.7,.2,1)' })
}
export const actor = () => state.actor || null
export async function commit(change, message) {
  const { id, latest: before } = state.book
  const result = await api('update', { id, revision: before, actor: actor(), change })
  if (state.book.id !== id) return
  await state.load(id)
  notify(result.revision === before ? '変更はありませんでした。' : message + '　版 ' + result.revision)
}

export function tabs(action, attr, value, items, label) {
  return `<div class="tabs" role="group" aria-label="${esc(label)}">${items
    .map(
      ([id, name, count]) =>
        `<button data-action="${action}" data-${attr}="${id}" aria-pressed="${id === value}">${id === value ? '<i class="tab-marker"></i>' : ''}${esc(name)}${count == null ? '' : `<span>${count}</span>`}</button>`,
    )
    .join('')}</div>`
}
export const signed = (value) => (value > 0n ? '+' : '') + fmt(value) + '円'
export function saleRows(ids) {
  return ids
    .map(
      (id) =>
        `<div class="pair"><span>${esc(id)}</span><strong>${yen(state.sales.get(id).yen)}</strong></div>`,
    )
    .join('')
}
export function showGroup(g) {
  const payments = state.book.job.payments.filter((p) => p.group === g.group)
  modal(
    g.group,
    `<div class="group-detail"><h3>売上</h3>${saleRows(g.sales) || '<p class="muted">売上なし</p>'}
    <h3>入金</h3>${payments.map((p) => `<div class="pair"><span>${esc(p.id)}</span><strong>${yen(p.yen)}</strong></div>`).join('') || '<p class="muted">入金なし</p>'}
    <div class="rule"></div><div class="pair"><span>差額</span><strong>${signed(delta(g))}</strong></div>
    <div class="pair"><span>役員承認</span>${approval(g.executive)}</div>
    <div class="pair"><span>適用ルール</span><code>${esc(g.rule_id)}</code></div></div>`,
  )
}
