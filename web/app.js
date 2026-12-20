import {
  $,
  state as s,
  esc,
  field,
  modal,
  close,
  api,
  notify,
  fail,
  readJSON,
  download,
  saveJSON,
  revision,
  commit,
} from './common.js'
import { dataPage, dataActions, dataChange, resetData } from './data.js'
import { allocationActions } from './allocation.js'
import { reportActions, reportPage, resetReport } from './report.js'
import { rulesPage, ruleActions, ruleChange, resetRules } from './rules.js'
import { pages, shellActions, renderPage } from './shell.js'
import { matchPage, matchActions, closeDetail, resetSelection } from './match.js'
import { archivePage, historyPage, groupsPage, bookActions, resetGroups } from './books.js'

const views = {
  match: matchPage,
  groups: groupsPage,
  data: dataPage,
  rules: rulesPage,
  report: reportPage,
  history: historyPage,
  archive: archivePage,
}
function render() {
  closeDetail()
  renderPage(views[s.page]())
}
s.render = render

let sequence = 0
async function load(id, rev) {
  const token = ++sequence
  const book = await api('load', { id, revision: rev })
  if (token !== sequence) return
  const changed = s.book?.id !== id
  s.book = book
  localStorage.facetLast = id
  if (changed) {
    resetGroups()
    resetData()
    resetReport()
  }
  resetRules()
  s.sales = new Map(book.job.sales.map((e) => [e.id, e]))
  s.groups = new Map(book.groups.map((row) => [row.group, row]))
  const pending = new Map(book.view.remaining.map((row) => [row.payment, row.candidates]))
  const confirmed = new Map(book.confirmed.map((row) => [row.payments[0], row]))
  s.payments = book.job.payments.map((row, i) => {
    const options = pending.get(row.id) || []
    const done = confirmed.get(row.id)
    const status = done ? 'done' : options.length > 1 ? 'many' : options.length ? 'single' : 'missing'
    const keywords = [row.id, row.group, ...s.groups.get(row.group).sales].join(' ').toLocaleLowerCase()
    return { ...row, i, options, done, status, keywords }
  })
  resetSelection(changed)
  render()
}
s.load = load

async function openBook(id) {
  s.home = await api('home')
  s.page = 'match'
  history.replaceState(null, '', '#match')
  await load(id)
  window.scrollTo(0, 0)
}
s.openBook = openBook

function go(page) {
  if (s.page === page) render()
  else location.hash = page
}
s.go = go

function help() {
  modal(
    'Facet の使い方',
    `<ol class="guide">
    <li><b>入金照合</b><p>サンプルの B01 は売上 A01 と A02 の合計10万円に一致します。「この候補で確定」を押します。</p></li>
    <li><b>グループ集計</b><p>北辰工業は入金が1円不足しています。取引先名を押すと売上と入金の内訳が開きます。</p></li>
    <li><b>承認ルール</b><p>「しきい値で作成」で 100000 を指定して検証すると、B01 の承認要否の変化を確認できます。台帳への適用には Z3 が必要です。</p></li>
    <li><b>帳票出力と履歴</b><p>確定一覧を Excel や PDF で保存できます。以前の版に戻すには変更履歴から版を選び、復元します。</p></li>
    <li><b>データ準備</b><p>「変換例を試す」で12手順を確認できます。自分のファイルを使うときは「新規台帳」で売上と入金を追加します。入力用の Excel は台帳管理から保存できます。</p></li>
  </ol><h3>キーボード操作</h3><div class="pair"><span>移動先を検索</span><kbd>⌘ K / Ctrl K</kbd></div><div class="pair"><span>入金を絞り込む</span><kbd>/</kbd></div><div class="pair"><span>前後の入金へ</span><kbd>↑ ↓</kbd></div>`,
  )
}

const actions = {
  ...dataActions,
  ...ruleActions,
  ...allocationActions,
  ...shellActions,
  ...matchActions,
  ...bookActions,
  ...reportActions,
  close,
  help,
  dismiss: () => {
    $('#toast').hidden = true
  },
  actor: () =>
    modal(
      '操作者を設定',
      field(
        '履歴に記録する名前',
        `<input name="actor" value="${esc(s.actor)}" maxlength="80" placeholder="例　田中" autofocus>`,
      ) +
        '<p class="hint">このブラウザで次回以降の操作に使います。本人確認は行いません。空にすると未設定に戻ります。</p>',
      '保存',
      (form) => {
        s.actor = form.get('actor').trim()
        localStorage.facetActor = s.actor
        render()
      },
    ),
  refresh: async () => {
    s.home = await api('home')
    await load(s.book.id)
    notify('最新版を読み込みました。')
  },
  new: () => {
    resetData(true)
    go('data')
  },
  switch: (el) => openBook(el.dataset.id),
  sample: () =>
    modal(
      '新しいサンプル台帳',
      field(
        '台帳名',
        '<input required name="name" maxlength="80" value="入金照合サンプル ' +
          (s.home.books.length + 1) +
          '">',
      ),
      '作成',
      async (form) => {
        const { id } = await api('create', { name: form.get('name'), recipe: s.home.sample })
        await openBook(id)
      },
    ),
  view: (el) => load(s.book.id, BigInt(el.dataset.rev)),
  restore: () => {
    const target = revision().revision
    modal(
      '版 ' + target + ' を復元',
      `<p>版 ${s.book.latest} の確定内容と承認ルールを、版 ${target} の状態に戻します。現在の状態も履歴に残ります。</p>`,
      'この版を復元',
      () => commit({ action: 'restore', target }, '版 ' + target + ' を復元しました。'),
    )
  },
  backup: () => download('backup', { id: s.book.id }, s.book.name + '_book.json'),
  job: () => saveJSON(s.book.job, s.book.name + '_job.json'),
  'input-workbook': () => download('input_workbook', { id: s.book.id }, s.book.name + '_inputs.xlsx'),
  'recipe-save': () => download('recipe', { id: s.book.id }, s.book.name + '_recipe.json'),
  recover: () =>
    modal(
      'バックアップを開く',
      '<p>別の台帳として追加します。保存済みの台帳は変更されません。</p>' +
        field('新しい台帳名', '<input required name="name" maxlength="80" value="復元した台帳">') +
        field('台帳ファイル', '<input type="file" name="book" accept=".json" required>'),
      '開く',
      async (form) => {
        const { id } = await api('recover', {
          name: form.get('name'),
          book: await readJSON(form.get('book')),
        })
        await openBook(id)
      },
    ),
  checkpoint: () =>
    modal(
      '保管した台帳と照合',
      '<p>保管時の版まで入力、承認ルール、確定内容、履歴が一致するかを確認します。</p>' +
        field('保管済みファイル', '<input type="file" name="book" accept=".json" required>'),
      '照合',
      async (form) => {
        const result = await api('check', { id: s.book.id, book: await readJSON(form.get('book')) })
        notify('版 ' + result.checked_through + ' まで一致しました。')
      },
    ),
}

document.addEventListener('click', async (event) => {
  if (
    event.target.closest('nav a')?.getAttribute('href') === location.hash &&
    document.body.classList.contains('menu-open')
  )
    shellActions.menu()
  const control = event.target.closest('[data-action]')
  if (!control || control.disabled || control.dataset.busy) return
  const action = actions[control.dataset.action]
  if (!action) return
  event.preventDefault()
  control.dataset.busy = 'true'
  try {
    await action(control)
  } catch (error) {
    fail(error)
  } finally {
    delete control.dataset.busy
  }
})
document.addEventListener('change', async (event) => {
  const el = event.target
  try {
    if (el.id === 'workspace') await openBook(el.value)
    if (s.page === 'data') await dataChange(el)
    if (s.page === 'rules') await ruleChange(el)
  } catch (error) {
    fail(error)
  }
})
function page() {
  const next = location.hash.slice(1)
  return Object.hasOwn(pages, next) ? next : 'match'
}
window.addEventListener('hashchange', () => {
  if (!s.book || location.hash === '#main') return
  s.page = page()
  render()
  window.scrollTo(0, 0)
})
async function start() {
  s.page = page()
  s.home = await api('home')
  const book = s.home.books.find((b) => b.id === localStorage.facetLast) || s.home.books[0]
  await load(book.id)
}
start().catch((error) => {
  $('#app').innerHTML =
    `<div class="boot"><h1>台帳を開けません</h1><p>${esc(error.message)}</p><button class="btn" data-action="retry">再読み込み</button></div>`
  actions.retry = () => location.reload()
})
