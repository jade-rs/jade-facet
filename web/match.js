import {
  $,
  $$,
  state as s,
  esc,
  yen,
  total,
  delta,
  icon,
  button,
  tool,
  heading,
  tabs,
  tag,
  empty,
  approval,
  modal,
  historical,
  commit,
  transition,
  saleRows,
  signed,
  showGroup,
} from './common.js'
import { filtered, select, perPage } from './selection.mjs'
import { inspectAllocation } from './allocation.js'

const statuses = {
  single: ['候補あり', 'blue'],
  many: ['複数候補', 'purple'],
  missing: ['要確認', 'orange'],
  done: ['確定済み', 'green'],
}
const narrow = matchMedia('(max-width: 899px)')
const sheet = $('#sheet-detail')
let cursor
const selectedPayment = () => s.payments.find((row) => row.id === cursor.selected)
const visible = () => filtered(s.payments, cursor)
export function resetSelection(changed) {
  cursor = select(s.payments, changed ? {} : cursor, { candidate: 0 })
}

function summary() {
  const rows = s.payments
  const done = rows.filter((r) => r.done).length
  const missing = rows.filter((r) => r.status === 'missing').length
  const ready = rows.length - done - missing
  const counts = [
    ['done', '確定済み', done],
    ['ready', '候補あり', ready],
    ['missing', '要確認', missing],
  ]
  const current = $('.distribution')
  if (current?.dataset.book === s.book.id) {
    const previous = Array.from(current.children, (span) => Number(span.style.flexGrow))
    queueMicrotask(() => {
      $$('.distribution span').forEach((span, i) => {
        const next = counts[i][2]
        if (previous[i] !== next) transition(span, [{ flexGrow: previous[i] }, { flexGrow: next }], 320)
      })
    })
  }
  return `<div class="payment-summary">
    <div class="sum-total"><span>入金総額<span>${rows.length} 件</span></span><strong>${yen(total(rows, 'yen'))}</strong></div>
    <div class="breakdown">
      <div class="distribution" data-book="${esc(s.book.id)}" aria-hidden="true">${counts.map(([id, , count]) => `<span class="${id}" style="flex:${count} 0 0%"></span>`).join('')}</div>
      <div class="legend">${counts.map(([id, label, count]) => `<button data-action="filter" data-filter="${id}" class="${id}" aria-pressed="${cursor.filter === id}"><i></i>${label} <strong>${count}</strong></button>`).join('')}</div>
    </div>
  </div>`
}

function filters() {
  return tabs(
    'filter',
    'filter',
    cursor.filter,
    [
      ['all', 'すべて'],
      ['open', '未確定'],
      ['ready', '候補あり'],
      ['missing', '要確認'],
      ['done', '確定済み'],
    ],
    '入金の状態',
  )
}
export function matchPage() {
  const count = unique().length
  const disabled = historical() || !count
  const tools =
    button('inspect-allocation', '割当を検証', 'shield') +
    button(
      'bulk',
      count ? count + '件を一括確定' : '一括確定',
      null,
      'primary',
      disabled ? 'disabled title="重複のない単一候補を最新版で確定できます"' : '',
    )
  return `${heading('入金照合', tools)}${summary()}
    <div class="match-layout">
      <section class="list-panel" aria-label="入金一覧">
        <div class="list-tools">
          ${filters()}
          <label class="search">${icon('search', 16)}<input type="search" id="search" placeholder="取引先・ID" value="${esc(cursor.search)}" aria-label="取引先・ID を検索"><kbd>/</kbd></label>
        </div>
        <div id="list">${paymentList()}</div>
      </section>
      <div id="detail" class="inspector" aria-live="polite">${inspector()}</div>
    </div>`
}

function paymentList() {
  const all = visible()
  const pages = Math.ceil(all.length / perPage)
  const start = cursor.page * perPage
  const rows = all.slice(start, start + perPage)
  if (!rows.length)
    return (
      empty('該当する入金はありません。') +
      (cursor.search || cursor.filter !== 'all'
        ? `<div class="reset">${button('clear-filter', '絞り込みを解除')}</div>`
        : '')
    )
  return `<div class="scroll"><table class="payments">
    <thead><tr><th>入金 ID</th><th>取引先</th><th class="num">入金額</th><th>状態</th></tr></thead>
    <tbody>${rows
      .map(
        (
          r,
        ) => `<tr data-action="pick" data-index="${r.i}" class="${cursor.selected === r.id ? 'active' : ''}">
      <td><button class="row-btn" aria-pressed="${cursor.selected === r.id}" aria-label="${esc(r.id + ' ' + r.group + ' ' + yen(r.yen) + ' ' + statuses[r.status][0])}">${esc(r.id)}</button></td>
      <td><strong>${esc(r.group)}</strong><span class="compact-id">${esc(r.id)}</span></td><td class="num">${yen(r.yen)}</td>
      <td>${tag(...statuses[r.status])}</td></tr>`,
      )
      .join('')}</tbody></table></div>
    <div class="list-foot"><span>${all.length} 件の入金</span>${pages > 1 ? `${tool('prev', '前のページ', 'left', !cursor.page ? 'disabled' : '')}${cursor.page + 1} / ${pages}${tool('next', '次のページ', 'right', cursor.page === pages - 1 ? 'disabled' : '')}` : '<span class="key-help"><kbd>↑</kbd><kbd>↓</kbd> で選択</span>'}</div>`
}

function breakdown(ids) {
  const sales = ids.map((id) => s.sales.get(id))
  const sum = total(sales, 'yen')
  return `${sales.length > 1 ? `<span class="splits" aria-hidden="true">${sales.map((row) => `<i style="flex:${sum ? Number(row.yen) / Number(sum) : 1}"></i>`).join('')}</span>` : ''}
    <span class="allocations">${sales.map((row) => `<span class="sale-line"><span><i></i>${esc(row.id)}</span><strong>${yen(row.yen)}</strong></span>`).join('')}</span>`
}

function inspector() {
  const r = selectedPayment()
  if (!r) return empty('対象の入金がありません。')
  const all = visible()
  const index = all.indexOf(r)
  const disabled = historical() ? 'disabled' : ''
  const head = `<div class="detail-head"><span>入金 ${esc(r.id)}</span><div class="spacer"></div>
    ${tool('previous-payment', '前の入金', 'up', !index ? 'disabled' : '')}
    ${tool('next-payment', '次の入金', 'down', index + 1 === all.length ? 'disabled' : '')}
    ${tool('hide-detail', '一覧へ戻る', 'x')}</div>
    <div class="detail-body"><div class="detail-title"><h2>${esc(r.group)}</h2>${tag(...statuses[r.status])}</div>
    <div class="detail-amount">${yen(r.yen)}</div><div class="feedback" role="alert" hidden></div>`
  if (r.done)
    return (
      head +
      `<h3>確定した売上</h3>${breakdown(r.done.sales)}
    <div class="rule"></div>
    <div class="pair"><span>役員承認</span>${approval(r.done.executive)}</div>
    <div class="pair"><span>適用ルール</span><code>${esc(r.done.rule_id)}</code></div>
    ${button('cancel', '確定を取り消す', 'undo', 'wide finish', disabled)}</div>`
    )
  if (!r.options.length) {
    const g = s.groups.get(r.group)
    const used = new Set(s.book.confirmed.flatMap((x) => x.sales))
    const remaining = g.sales.filter((id) => !used.has(id))
    return (
      head +
      `<h3>未使用の売上</h3>
      ${saleRows(remaining) || '<p class="muted">使える売上がありません。</p>'}
      <div class="pair difference"><span>取引先全体の差額</span><strong>${signed(delta(g))}</strong></div>
      <p class="explain">同じ取引先の売上を3件まで組み合わせても、入金額に一致しません。</p>
      ${button('group-detail', 'グループの内訳を見る', null, 'wide finish')}</div>`
    )
  }
  const multiple = r.options.length > 1
  const options = r.options
    .map(
      (ids, i) => `<label class="candidate ${i === cursor.candidate ? 'selected' : ''}">
    ${multiple ? `<span class="opt-title"><input type="radio" name="candidate" value="${i}" ${i === cursor.candidate ? 'checked' : ''}>候補 ${i + 1}<small>売上 ${ids.length} 件</small></span>` : ''}
    ${breakdown(ids)}</label>`,
    )
    .join('')
  return (
    head +
    `<div class="between"><h3>${multiple ? '照合候補' : '売上の内訳'}</h3><small>${multiple ? r.options.length + ' 通り' : r.options[0].length + ' 件'}</small></div>
    <div class="candidates ${multiple ? 'multiple' : ''}">${options}</div>
    <div class="pair difference"><span>差額</span><strong class="accent">${icon('check', 14)} ¥0</strong></div>
    ${button('confirm', 'この候補で確定', 'check', 'wide finish primary', disabled)}
    <p class="hint">${historical() ? '確定するには最新版に戻ってください。' : '確定した売上は他の入金の候補から外れます。'}</p></div>`
  )
}

function unique() {
  const counts = new Map()
  for (const r of s.payments)
    for (const ids of r.options) for (const id of ids) counts.set(id, (counts.get(id) || 0) + 1)
  return s.payments.filter((r) => r.options.length === 1 && r.options[0].every((id) => counts.get(id) === 1))
}
function bulk() {
  const rows = unique()
  const choices = rows.map((r) => ({ payment: r.id, sales: r.options[0] }))
  modal(
    '一括確定の確認',
    `<p>候補が1つだけで、他の入金の候補と売上が重ならない ${rows.length} 件を確定します。</p>
    <div class="mini-list">${rows.map((r) => `<div class="pair"><div>${esc(r.group)}<small>${esc(r.id)} ・ ${esc(r.options[0].join(' + '))}</small></div><strong>${yen(r.yen)}</strong></div>`).join('')}</div>
    <div class="pair"><strong>合計</strong><strong>${yen(total(rows, 'yen'))}</strong></div>`,
    rows.length + '件を確定',
    () => commit({ action: 'confirm', choices }, rows.length + '件を確定しました。'),
  )
}

function openDetail() {
  if (!narrow.matches || !cursor.selected || sheet.open) return
  sheet.append($('#detail'))
  sheet.showModal()
  $('[data-action=hide-detail]', sheet).focus({ preventScroll: true })
}
export function closeDetail() {
  if (sheet.open) sheet.close()
  if (sheet.firstElementChild) $('.match-layout')?.append(sheet.firstElementChild)
}
sheet.addEventListener('close', () => {
  if (sheet.open || !sheet.firstElementChild) return
  closeDetail()
  $('.active .row-btn')?.focus({ preventScroll: true })
})
narrow.addEventListener('change', () => {
  if (!narrow.matches) closeDetail()
})

function redraw(change, { pick = false, focus = false } = {}) {
  const prev = cursor
  cursor = select(s.payments, cursor, change)
  const panel = $('#detail')
  const differentList = prev.page !== cursor.page || prev.search !== cursor.search
  if (differentList) $('#list').innerHTML = paymentList()
  else
    for (const tr of $$('.payments tr[data-index]')) {
      const active = s.payments[tr.dataset.index].id === cursor.selected
      tr.classList.toggle('active', active)
      $('.row-btn', tr).setAttribute('aria-pressed', String(active))
    }
  const lastControl = panel.contains(document.activeElement) ? document.activeElement.dataset.action : null
  if (prev.selected !== cursor.selected || differentList) {
    panel.innerHTML = inspector()
    if (lastControl)
      $(`[data-action="${lastControl}"]:not([disabled])`, panel)?.focus({ preventScroll: true })
    if (sheet.open) sheet.scrollTop = 0
    if (sheet.open || !narrow.matches)
      transition($('.detail-body', panel), [
        { opacity: 0.55, transform: 'translateY(4px)' },
        { opacity: 1, transform: 'none' },
      ])
  }
  if (pick) openDetail()
  if (!sheet.open && (pick || focus)) {
    const target = $('.active .row-btn')
    if (focus) target?.focus({ preventScroll: true })
    target?.closest('tr').scrollIntoView({ block: 'nearest' })
  }
}
s.revealPayment = (row) => {
  cursor = select(s.payments, {}, { selected: row.id })
  if (s.page === 'match') {
    s.render()
    redraw({}, { pick: true, focus: true })
  } else {
    window.addEventListener(
      'hashchange',
      () => {
        if (s.page === 'match') redraw({}, { pick: true, focus: true })
      },
      { once: true },
    )
    s.go('match')
  }
}

export const matchActions = {
  'inspect-allocation': () => {
    const row = selectedPayment()
    inspectAllocation(row, row?.options[cursor.candidate])
  },
  filter: (el) => {
    cursor = select(s.payments, cursor, { filter: el.dataset.filter })
    s.render()
  },
  'clear-filter': () => {
    cursor = select(s.payments)
    s.render()
    $('#search').focus()
  },
  prev: () => redraw({ page: cursor.page - 1 }, { focus: true }),
  next: () => redraw({ page: cursor.page + 1 }, { focus: true }),
  'previous-payment': () => redraw({ move: -1 }),
  'next-payment': () => redraw({ move: 1 }),
  'hide-detail': () => sheet.close(),
  pick: (el) => redraw({ selected: s.payments[el.dataset.index].id }, { pick: true }),
  confirm: async () => {
    const row = selectedPayment()
    const choice = { payment: row.id, sales: row.options[cursor.candidate] }
    await commit({ action: 'confirm', choices: [choice] }, row.id + ' を確定しました。')
  },
  cancel: () => {
    const payment = cursor.selected
    modal(
      '確定を取り消す',
      `<p>${esc(payment)} の売上を候補に戻します。変更履歴は残ります。</p>`,
      '確定を取り消す',
      () => commit({ action: 'cancel', payment }, payment + ' の確定を取り消しました。'),
      'danger',
    )
  },
  bulk,
  'group-detail': () => showGroup(s.groups.get(selectedPayment().group)),
}

document.addEventListener('input', ({ target }) => {
  if (target.id === 'search') redraw({ search: target.value })
})
document.addEventListener('change', ({ target }) => {
  if (target.name !== 'candidate') return
  cursor = select(s.payments, cursor, { candidate: Number(target.value) })
  $$('.candidate').forEach((el, i) => el.classList.toggle('selected', i === cursor.candidate))
})
document.addEventListener('keydown', (event) => {
  if (
    s.page !== 'match' ||
    !s.book ||
    event.defaultPrevented ||
    event.isComposing ||
    event.metaKey ||
    event.altKey ||
    event.ctrlKey
  )
    return
  if ($('#dialog[open], #palette[open], .menu-open')) return
  if (event.target.matches('input,select,textarea,[contenteditable]')) return
  if (event.key === '/' && !sheet.open) {
    event.preventDefault()
    $('#search').select()
  }
  if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
    event.preventDefault()
    redraw({ move: event.key === 'ArrowDown' ? 1 : -1 }, { focus: true })
  }
})
