import {
  $,
  state as s,
  esc,
  yen,
  total,
  delta,
  icon,
  button,
  tag,
  heading,
  tabs,
  when,
  empty,
  approval,
  signed,
  showGroup,
  range,
  historical,
} from './common.js'

let groupFilter = 'all'
export function resetGroups() {
  groupFilter = 'all'
}

function ledger() {
  return `<span class="ledger" aria-hidden="true"><i class="bookmark"></i><i class="edge"></i>
    <span class="cover"><i></i><svg width="28" height="28" viewBox="0 0 32 32" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round">
      <path d="m16 2 13 7-13 7L3 9z M3 9v14l13 7 13-7V9 M16 16v14 M3 16l13 7 13-7 M10 5.8l13 7"/>
    </svg></span></span>`
}
function actionRow(label, note, actions) {
  return `<div class="file-action"><div><strong>${label}</strong><small>${note}</small></div><div class="actions">${actions}</div></div>`
}
const otherBooks = () => s.home.books.filter((b) => b.id !== s.book.id)
function bookList(search = '') {
  const list = otherBooks().filter((b) =>
    b.name.toLocaleLowerCase().includes(search.trim().toLocaleLowerCase()),
  )
  return (
    list
      .map(
        (
          b,
        ) => `<button class="book-line" data-action="switch" data-id="${esc(b.id)}" title="${esc(b.name)} · ${esc(b.id)}">
    ${icon('book', 17)}<strong>${esc(b.name)}</strong><small>${b.created ? when(b.created) + ' 作成' : ''}</small>${icon('right', 14)}</button>`,
      )
      .join('') || empty('台帳が見つかりません。')
  )
}
export function archivePage() {
  const { job, view, confirmed, name, latest } = s.book
  const fileButton = (action, label, forData) =>
    button(action, label, 'download', 'small', `aria-label="${forData}を ${label} で保存"`)
  const tools = button('sample', 'サンプルを複製') + button('new', '新規台帳', 'plus', 'primary')
  const count = otherBooks().length
  return `${heading('台帳管理', tools)}
    <section class="current-book">
      ${ledger()}
      <div class="book-info"><h2>${esc(name)}</h2><div class="book-meta">版 ${view.revision}<span>売上 ${job.sales.length} 件</span><span>入金 ${job.payments.length} 件</span></div></div>
      <div class="book-stat"><small>入金総額</small><strong>${yen(total(job.payments, 'yen'))}</strong></div>
      <div class="book-link"><a href="#match" class="btn">入金照合へ ${icon('arrow', 15)}</a></div>
    </section>
    <div class="file-grid">
      <section><h2>バックアップ</h2>
        ${actionRow('台帳全体', '最新版（版 ' + latest + '）の入力・確定内容・ルール・履歴', button('backup', '台帳を保存', null, 'small'))}
        ${actionRow('保管済みの台帳と照合', 'バックアップ作成時までの履歴を比較', button('checkpoint', '照合する', null, 'small'))}
        ${actionRow('バックアップから復元', '別の台帳としてこの端末に追加', button('recover', '読み込む', null, 'small'))}
      </section>
      <section><h2>書き出し</h2>
        ${actionRow('入力データ', '売上と入金の明細', fileButton('input-workbook', 'Excel', '入力データ') + fileButton('job', 'JSON', '入力データ'))}
        ${actionRow('確定内容', '版 ' + view.revision + ' で確定した ' + confirmed.length + ' 件の割当', fileButton('save-choices', 'JSON', '確定内容'))}
        ${actionRow('元の表と変換手順', 'バックアップに含まれない変換前のデータ', fileButton('recipe-save', 'JSON', '元の表と変換手順'))}
      </section>
    </div>
    <p class="file-note">${icon('lock', 14)}台帳はこの端末に保存されます。書き出したファイルには取引明細や操作者名が含まれる場合があります。</p>
    ${
      count
        ? `<section class="book-list"><div class="between"><h2>ほかの台帳 <small>${count}</small></h2>
      ${count > 4 ? `<label class="search">${icon('search', 16)}<input id="book-search" type="search" aria-label="台帳名を検索" placeholder="台帳名を検索"></label>` : ''}</div>
      <div id="book-results">${bookList()}</div></section>`
        : ''
    }`
}
document.addEventListener('input', ({ target }) => {
  if (target.id === 'book-search') $('#book-results').innerHTML = bookList(target.value)
})

function comparison({ paid, due }, ceiling) {
  const bar = (n) => `<i style="width:${ceiling ? (Number(n) * 100) / ceiling : 0}%"></i>`
  return `<div class="compare" aria-hidden="true">${bar(due)}${bar(paid)}</div>`
}
export function groupsPage() {
  const groups = s.book.groups
  const mismatch = groups.filter((g) => !g.matched)
  const executive = groups.filter((g) => g.executive)
  const visible = { all: groups, mismatch, executive }[groupFilter]
  const maximum = groups.reduce((m, g) => Math.max(m, Number(g.due), Number(g.paid)), 0)
  const due = total(visible, 'due')
  const paid = total(visible, 'paid')
  const controls = tabs(
    'group-filter',
    'filter',
    groupFilter,
    [
      ['all', 'すべて', groups.length],
      ['mismatch', '不一致', mismatch.length],
      ['executive', '承認が必要', executive.length],
    ],
    '取引先の絞り込み',
  )
  return `${heading('グループ集計', button('to-report', '帳票を開く', 'report', 'primary'))}
    <div class="group-summary">${[
      ['売上額', yen(due)],
      ['入金額', yen(paid)],
      ['差額', signed(paid - due)],
    ]
      .map(([label, value]) => `<div><span>${label}</span><strong>${value}</strong></div>`)
      .join('')}</div>
    <div class="between group-tools">${controls}<span class="chart-key"><i></i>売上<i></i>入金</span></div>
    ${
      visible.length
        ? `<div class="scroll"><table class="groups">
      <thead><tr><th>取引先</th><th class="comparison">売上と入金</th><th class="num">売上額</th><th class="num">入金額</th><th class="num">差額</th><th>照合</th><th>役員承認</th></tr></thead>
      <tbody>${visible
        .map(
          (
            r,
          ) => `<tr data-action="inspect-group" data-group="${esc(r.group)}"><td><button class="text-link">${esc(r.group)}</button></td>
      <td class="comparison">${comparison(r, maximum)}</td><td class="num">${yen(r.due)}</td><td class="num">${yen(r.paid)}</td>
      <td class="num ${!r.matched ? 'negative' : ''}">${signed(delta(r))}</td>
      <td>${r.matched ? tag('一致', 'green') : tag('不一致', 'orange')}</td>
      <td>${approval(r.executive)}</td></tr>`,
        )
        .join('')}</tbody></table></div>
      <p class="hint">取引先を選ぶと売上・入金の内訳と適用ルールを確認できます。差額は入金額から売上額を引いた金額です。</p>`
        : empty('該当する取引先はありません。')
    }`
}

const actionName = {
  confirm: '消込を確定',
  cancel: '確定を取り消し',
  restore: '過去版を復元',
  policy: '承認ルールを変更',
  init: '台帳を作成',
}
export function historyPage() {
  const { history, view, latest, confirmed, active } = s.book
  const created = s.home.books.find((b) => b.id === s.book.id)?.created
  const rows = [
    { revision: history.base_revision, action: 'init', audit: { recorded_at_ms: created } },
    ...history.entries,
  ].reverse()
  return `${heading('変更履歴', button('refresh', '最新版を読み込む', 'refresh'))}
    <div class="history-layout">
      <section class="timeline" aria-label="版を選択">${rows
        .map((row) => {
          const op = row.action
          const here = row.revision === view.revision
          const title = op === 'init' && row.revision !== 0 ? '保存済みの開始版' : actionName[op]
          return `<button data-action="view" data-rev="${row.revision}" aria-pressed="${here}" ${here ? 'disabled' : ''}>
          <span class="rev">版 ${row.revision}${row.revision === latest ? tag('最新', 'green') : ''}</span>
          <strong>${title}${op === 'restore' ? '（版 ' + row.source_revision + '）' : ''}</strong>
          <small>${when(row.audit?.recorded_at_ms)}</small>${row.audit?.actor ? `<span>${esc(row.audit.actor)}</span>` : ''}</button>`
        })
        .join('')}</section>
      <section class="version-pane">
        <div class="between"><h2>版 ${view.revision} の内容</h2>${!historical() ? tag('最新版', 'green') : tag('過去の版')}</div>
        <div class="history-summary"><span>確定済み ${confirmed.length} 件</span><strong>${yen(total(confirmed, 'paid'))}</strong></div>
        ${
          confirmed.length
            ? `<div class="scroll"><table><thead><tr><th>取引先</th><th>入金 ID</th><th>売上 ID</th><th class="num">確定額</th><th>役員承認</th><th>ルール</th></tr></thead>
          <tbody>${confirmed.map((r) => `<tr><td>${esc(r.group)}</td><td>${r.payments.map(esc).join('、')}</td><td>${r.sales.map(esc).join('、')}</td><td class="num">${yen(r.paid)}</td><td>${approval(r.executive)}</td><td>${esc(r.rule_id)}</td></tr>`).join('')}</tbody></table></div>`
            : `<div class="history-empty">この版に確定済みの入金はありません。<a href="#match" class="text-link">入金照合を開く ${icon('arrow', 15)}</a></div>`
        }
        <div class="between rules-heading"><h3>承認ルール</h3><a class="text-link" href="#rules">決定表を見る ${icon('arrow', 14)}</a></div>
        <div class="scroll"><table><thead><tr><th>ルール ID</th><th>売上額</th><th>照合</th><th>役員承認</th></tr></thead>
        <tbody>${active.rows.map((r) => `<tr><td>${esc(r.id)}</td><td>${range(r)}</td><td>${r.matched == null ? '両方' : r.matched ? '一致' : '不一致'}</td><td>${approval(r.executive)}</td></tr>`).join('')}</tbody></table></div>
      </section>
    </div>`
}
export const bookActions = {
  'group-filter': (el) => {
    groupFilter = el.dataset.filter
    s.render()
  },
  'inspect-group': (el) => showGroup(s.groups.get(el.dataset.group)),
}
