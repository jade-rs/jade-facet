import {
  $,
  state as s,
  esc,
  amount,
  button,
  tool,
  tag,
  tabs,
  icon,
  heading,
  option,
  field,
  modal,
  close,
  fail,
  notify,
  api,
  importFile,
  readJSON,
  saveJSON,
  download,
  empty,
  total,
  yen,
} from './common.js'
import { refreshSources } from './refresh.mjs'

const sides = { sales: '売上', payments: '入金' }
const columns = { id: 'ID', group: '取引先・グループ', yen: '金額（円）' }
const ops = {
  filter: ['絞り込み', 'column', 'comparison', 'value'],
  select: ['列を選択', 'columns'],
  rename: ['列名を変更', 'column', 'name'],
  trim: ['前後の空白を削除', 'column'],
  normalize_yen: ['円表記を整数に変換', 'column'],
  add: ['固定値の列を追加', 'name', 'value'],
  append: ['表を縦に追加', 'source'],
  join: ['左外部結合', 'source', 'left', 'right'],
  group: ['グループごとに合計', 'key', 'value'],
  pivot: ['ピボット', 'key', 'attribute', 'value'],
  unpivot: ['ピボット解除', 'key', 'attribute', 'value'],
  sort: ['並べ替え', 'column', 'descending'],
}
const labels = {
  source: '相手の表',
  left: 'この表のキー',
  right: '相手のキー',
  column: '列',
  name: '新しい列名',
  value: '値',
  comparison: '条件',
  key: 'キー列',
  attribute: '属性',
  descending: '順序',
}
const comparisons = {
  eq: '等しい',
  ne: '等しくない',
  contains: '含む',
  ge: '以上（整数）',
  le: '以下（整数）',
}
const EXT = '.csv,.xlsx,.sqlite,.sqlite3,.db,.db3'
let work,
  side,
  grid,
  preview,
  error,
  name,
  generation = 0
const handles = new Map()
let automatic = false,
  reading = false,
  linkError = ''
const mapping = (source = '', names = []) => ({
  plan: { source, steps: [] },
  id: names.find((n) => /^(id|売上id|入金id|伝票番号)$/i.test(n)) || names[0] || '',
  group: names.find((n) => /^(group|取引先|グループ|得意先|会社名)$/i.test(n)) || names[1] || '',
  yen:
    names.find((n) => /^(yen|金額|売上額|入金額|請求額|amount)(（円）|\(円\))?$/i.test(n)) || names[2] || '',
})
function chooseSource(key, source) {
  const table = work.sources[source]
  work[key] = mapping(source, table?.columns)
}
export function resetData(blank = false) {
  generation++
  handles.clear()
  automatic = false
  linkError = ''
  name = blank ? '新しい台帳' : s.book.name + ' のコピー'
  side = 'sales'
  grid = null
  preview = null
  error = ''
  work = blank
    ? {
        sources: {},
        sales: mapping(),
        payments: mapping(),
        query: { min_yen: 1 },
        rule: { executive_at: 1000000 },
      }
    : null
}
function invalidate() {
  generation++
  preview = null
  const target = $('#job-preview')
  if (target) target.innerHTML = ''
}
async function refresh() {
  invalidate()
  const token = generation
  const plan = work[side].plan
  grid = null
  error = ''
  if (plan.source) {
    try {
      const result = await api('transform', { sources: work.sources, plan })
      if (token !== generation) return
      grid = result
    } catch (e) {
      if (token !== generation) return
      error = e.message
    }
  }
  if (s.page === 'data') {
    const top = $('.steps')?.scrollTop || 0
    s.render()
    if ($('.steps')) $('.steps').scrollTop = top
  }
}
async function loadRecipe() {
  const token = ++generation
  const recipe = await api('recipe', { id: s.book.id })
  if (token !== generation) return
  work = recipe
  await refresh()
}

function optionList(list, selected) {
  return list.map((v) => option(v, v, selected)).join('')
}
function gridTable(g) {
  return `<div class="scroll"><table class="grid-view"><thead><tr><th>#</th>${g.columns.map((c) => `<th>${esc(c)}</th>`).join('')}</tr></thead>
    <tbody>${g.rows
      .slice(0, 12)
      .map((r, i) => `<tr><td>${i + 1}</td>${r.map((c) => `<td>${esc(c)}</td>`).join('')}</tr>`)
      .join('')}</tbody>
    </table></div>`
}
function steps() {
  return work[side].plan.steps
    .map((step, i) => {
      const description = Object.entries(step)
        .filter(([k]) => k !== 'op')
        .map(([k, v]) =>
          k === 'comparison' ? comparisons[v] : k === 'descending' ? (v ? '降順' : '昇順') : String(v),
        )
        .join(' ・ ')
      return `<div class="step"><span class="number">${i + 1}</span>
      <button class="step-name" data-index="${i}" data-action="edit-step"><b>${ops[step.op][0]}</b><span>${esc(description)}</span></button>
      <div class="row">${tool('show-step', '手順 ' + (i + 1) + ' の結果', 'search', `data-index="${i}"`)}
      ${tool('up-step', '手順を上へ', 'up', `data-index="${i}" ${i === 0 ? 'disabled' : ''}`)}
      ${tool('down-step', '手順を下へ', 'down', `data-index="${i}" ${i === work[side].plan.steps.length - 1 ? 'disabled' : ''}`)}
      ${tool('remove-step', '手順を削除', 'x', `data-index="${i}"`)}</div></div>`
    })
    .join('')
}
function mappingFields() {
  const selected = work[side]
  return `<div class="fields">${Object.entries(columns)
    .map(([key, label]) =>
      field(
        label,
        `<select data-mapping="${key}">${!grid.columns.includes(selected[key]) ? '<option value="">選択してください</option>' : ''}${optionList(grid.columns, selected[key])}</select>`,
      ),
    )
    .join('')}</div>`
}
function prepare() {
  const sources = Object.keys(work.sources)
  const plan = work[side].plan
  const picker = `<input type="file" hidden id="import-sources" accept="${EXT}">`
  const tools = (empty = false) =>
    `<div class="actions">${button('add-source', empty ? 'ファイルを選択' : 'ファイルを追加', 'plus', empty ? 'primary' : 'small')}${window.showOpenFilePicker ? button('link-source', 'ファイルを連携', null, empty ? '' : 'small') : ''}${button('input-source', '表を入力', null, empty ? '' : 'small')}</div>`
  if (!sources.length)
    return `<section class="drop" data-drop>${picker}
    <div class="sheets" aria-hidden="true">${icon('data', 32)}${icon('data', 32)}</div>
    <h2>売上と入金のファイルを追加</h2><p>CSV・Excel・SQLite のファイルをここにドロップできます。</p>
    ${tools(true)}
    <p class="hint">1ファイル 8 MiB まで。売上と入金をまとめて選べます。</p></section>
    <div class="start-options"><div><h3>入力用の Excel が必要な場合</h3><p class="hint">現在の台帳の明細を使って、列名や金額の形式を確認できます。</p></div>
      ${button('input-workbook', '入力用 Excel', 'download')}</div>`
  return `<section class="panel transform" data-drop>${picker}
    <div class="bar">${tabs(
      'side',
      'side',
      side,
      [
        ['sales', '売上データ'],
        ['payments', '入金データ'],
      ],
      '変換する表',
    )}
    ${tools()}</div>
    ${
      handles.size
        ? `<div class="bar linked">
      <div><b>連携中の表　${handles.size} 件</b><p class="hint">${[...handles.keys()].map(esc).join('、')}</p></div>
      <label class="row"><input type="checkbox" id="auto-reload" ${automatic ? 'checked' : ''}>画面に戻ったときに自動更新</label>
      ${button('reload-source', 'すべて再読込', 'refresh', 'small')}
      <span id="link-state" role="status">${esc(linkError)}</span></div>`
        : ''
    }
    <div class="editor">
      <div class="flow">
        <div class="between"><h3>入力</h3>${button('list-sources', '元の表 ' + sources.length + ' 件', null, 'small')}</div>
        ${field('使用する表', `<select id="source-name"><option value="">表を選択</option>${optionList(sources, plan.source)}</select>`)}
        ${
          plan.source
            ? `<div class="row source-tools">
          ${button('replace-source', '差し替え', null, 'small')}${button('edit-source', '表を編集', null, 'small')}
          </div>`
            : ''
        }
        <div class="rule"></div>
        <h3>変換手順 <small>${plan.steps.length}</small></h3>
        <div class="steps">${steps() || '<p class="hint">元の表をそのまま使用します。</p>'}</div>
        ${button('add-step', '手順を追加', 'plus', 'wide', grid ? '' : 'disabled')}
        ${plan.steps.length ? button('clear-steps', '手順をクリア', 'undo', 'wide small') : ''}
      </div>
      <div class="preview">
        <div class="bar"><h3>変換結果 ${grid ? tag(grid.rows.length + '行 ・ ' + grid.columns.length + '列', 'neutral') : ''}</h3>
          <div class="actions">${button('grid-csv', 'CSV', null, 'small', grid ? '' : 'disabled')}${button('grid-xlsx', 'Excel', null, 'small', grid ? '' : 'disabled')}</div></div>
        ${error ? `<div class="feedback">${esc(error)}</div>` : grid ? gridTable(grid) : empty('ファイルを追加するか、表を入力してください。')}
        ${
          grid
            ? `<div class="map pad">${grid.rows.length > 12 ? '<p class="muted">先頭12行を表示しています。</p>' : ''}
          <h3>${sides[side]}の列を指定</h3>${mappingFields()}</div>`
            : ''
        }
      </div>
    </div>
  </section>`
}
export function dataPage() {
  const hasData = work && Object.keys(work.sources).length
  const tools =
    button('example-recipe', '変換例を試す') +
    button('read-recipe', 'JSON を開く') +
    (hasData ? button('save-work', '手順を保存', 'download') : '')
  const title = heading(
    'データ準備',
    tools + (hasData ? button('setup', '台帳の設定', 'arrow', 'primary') : ''),
  )
  if (!work) {
    loadRecipe().catch(fail)
    return title + '<div class="panel pad">保存した手順を読み込んでいます…</div>'
  }
  if (!hasData) return title + prepare()
  return (
    title +
    prepare() +
    `<section class="pad create-book">
    <div class="row between"><h2>台帳を作成</h2>
      <div class="row">${Object.entries(sides)
        .map(([k, v]) =>
          tag(
            work[k].plan.source === v ? v + 'を選択済み' : v + '　' + (work[k].plan.source || '未設定'),
            work[k].plan.source ? 'green' : 'orange',
          ),
        )
        .join('')}</div></div>
    <div class="fields setup">
      ${field('新しい台帳名', `<input id="new-name" maxlength="80" value="${esc(name)}">`)}
      ${field('対象にする売上の下限（円）', `<input id="minimum" inputmode="numeric" value="${esc(work.query.min_yen)}">`)}
      ${field('役員承認のしきい値（円）', `<input id="threshold" inputmode="numeric" value="${esc(work.rule.executive_at)}">`)}
      ${button('preview-job', '集計して確認', 'arrow', 'primary')}
    </div>
    <p class="hint">新しい台帳には指定したしきい値を使います。元の台帳の確定内容や決定表は引き継ぎません。</p>
    <div id="job-preview">${previewHTML()}</div>
  </section>`
  )
}
function previewHTML() {
  if (!preview) return ''
  const { job, groups, remaining } = preview
  return `<div class="rule"></div><div class="bar">
    <div><h3>売上 ${job.sales.length} 件 ・ 入金 ${job.payments.length} 件</h3>
      <p class="muted">対象売上 ${yen(total(groups, 'due'))} ／ 入金 ${yen(total(groups, 'paid'))} ／ 候補のある入金 ${remaining.filter((r) => r.candidates.length).length} 件</p></div>
    ${button('create-job', 'この内容で台帳を作成', 'check', 'primary')}</div>`
}
function recipe() {
  for (const key of Object.keys(sides)) {
    if (!work[key].plan.source) throw Error(sides[key] + 'の表を選択してください。')
  }
  return {
    ...work,
    query: { min_yen: amount(work.query.min_yen, '売上の下限') },
    rule: { executive_at: amount(work.rule.executive_at, '承認しきい値') },
  }
}
function addTables(sheets, replace = '') {
  if (replace && sheets.length !== 1) throw Error('差し替える表を1つ選んでください。')
  if (sheets.some((sheet) => !sheet.name.trim())) throw Error('表の名前を入力してください。')
  const added = []
  for (const sheet of sheets) {
    let key = replace || sheet.name
    for (let i = 2; !replace && Object.hasOwn(work.sources, key); i++) key = sheet.name + ' (' + i + ')'
    const { columns, rows } = sheet
    work.sources = { ...work.sources, [key]: { columns, rows } }
    handles.delete(key)
    if (sheet.handle) handles.set(key, { handle: sheet.handle, name: sheet.name })
    added.push(key)
  }
  linkError = ''
  if (!handles.size) automatic = false
  if (!replace && !work[side].plan.source) {
    const other = side === 'sales' ? 'payments' : 'sales'
    const patterns = {
      sales: /^(sales?|売上(?:一覧|明細)?)$/i,
      payments: /^(payments?|入金(?:一覧|明細)?)$/i,
    }
    const find = (key) => added.find((_, i) => patterns[key].test(sheets[i].name.trim()))
    const current = find(side) || added.find((key) => key !== find(other)) || added[0]
    chooseSource(side, current)
    const second = find(other) || added.find((key) => key !== current)
    if (!work[other].plan.source && second && second !== current) chooseSource(other, second)
  } else if (!replace) {
    notify(added.join('、') + ' を追加しました。「使用する表」や結合の相手に選べます。')
  }
  return refresh()
}
async function sheetsFrom(file, handle) {
  const sheets = await importFile(file)
  return sheets.map((sheet) => ({
    ...sheet,
    name: /\.csv$/i.test(file.name) ? file.name.slice(0, -4) : sheet.name,
    handle,
  }))
}
async function readFiles(files, replace = '') {
  const draft = work
  if (!files.length) return
  const sheets = []
  for (const file of files) sheets.push(...(await sheetsFrom(file)))
  if (draft !== work || s.page !== 'data') return
  if (replace && sheets.length > 1) {
    modal(
      '差し替える表を選択',
      field(
        'シート・テーブル',
        `<select name="index">${sheets.map((sh, i) => option(i, sh.name, 0)).join('')}</select>`,
      ),
      '差し替え',
      (form) => addTables([sheets[Number(form.get('index'))]], replace),
    )
    return
  }
  await addTables(sheets, replace)
}
function importTables(replace = '') {
  const picker = $('#import-sources')
  picker.multiple = !replace
  picker.value = ''
  picker.onchange = () => readFiles([...picker.files], replace).catch(fail)
  picker.click()
}
document.addEventListener('dragover', (event) => {
  if (!event.dataTransfer.types.includes('Files')) return
  event.preventDefault()
  const zone = $('[data-drop]')
  const allowed = zone && !$('dialog[open]') && zone.contains(event.target)
  event.dataTransfer.dropEffect = allowed ? 'copy' : 'none'
  zone?.classList.toggle('dragging', Boolean(allowed))
})
document.addEventListener('dragleave', (event) => {
  const zone = $('[data-drop]')
  if (zone && !zone.contains(event.relatedTarget)) zone.classList.remove('dragging')
})
document.addEventListener('drop', (event) => {
  if (!event.dataTransfer.files.length) return
  event.preventDefault()
  const zone = $('[data-drop]')
  zone?.classList.remove('dragging')
  if (!zone || !zone.contains(event.target) || $('dialog[open]')) return
  readFiles([...event.dataTransfer.files]).catch(fail)
})
function csvText(g) {
  const cell = (c) => (/[",\n\r]/.test(c) ? '"' + c.replaceAll('"', '""') + '"' : c)
  return [g.columns, ...g.rows].map((row) => row.map(cell).join(',')).join('\n')
}
function inputSource(source = '') {
  const previous = source ? csvText(work.sources[source]) : 'id,group,yen\n'
  modal(
    source ? '元の表を編集' : '表を入力',
    field(
      '表の名前',
      `<input name="name" value="${esc(source || sides[side])}" ${source ? 'readonly' : ''} required>`,
    ) +
      field('見出しを含む CSV', `<textarea class="source" name="csv" required>${esc(previous)}</textarea>`) +
      (handles.has(source) ? '<p class="hint">編集を反映するとこの表のファイル連携を解除します。</p>' : '') +
      '<p class="hint">例　A01,青葉商店,60000</p>',
    '反映する',
    async (form) => {
      const [sheet] = await importFile(new File([form.get('csv')], 'table.csv'))
      sheet.name = form.get('name')
      await addTables([sheet], source)
    },
  )
}

async function editStep(index) {
  const plan = work[side].plan
  const original = plan.steps[index] || { op: 'filter' }
  const before =
    index === plan.steps.length
      ? grid
      : await api('transform', {
          sources: work.sources,
          plan: { ...plan, steps: plan.steps.slice(0, index) },
        })
  const sources = Object.keys(work.sources)
  const controls = () => {
    const op = $('#step-type').value
    const old = original.op === op ? original : {}
    const source =
      $('#other-source')?.value || old.source || sources.find((x) => x !== plan.source) || sources[0]
    const fields = ops[op].slice(1).map((key) => {
      let control
      const value = old[key] ?? ''
      switch (key) {
        case 'columns':
          return `<div class="check-grid">${before.columns.map((c) => `<label class="row"><input type="checkbox" name="columns" value="${esc(c)}" ${!old.columns || old.columns.includes(c) ? 'checked' : ''}>${esc(c)}</label>`).join('')}</div>`
        case 'source':
          control = `<select id="other-source" name="source">${optionList(sources, source)}</select>`
          break
        case 'right':
          control = `<select name="right">${optionList(work.sources[source].columns, value)}</select>`
          break
        case 'comparison':
          control = `<select name="comparison">${Object.entries(comparisons)
            .map(([k, v]) => option(k, v, value))
            .join('')}</select>`
          break
        case 'descending':
          control = `<select name="descending">${option('false', '昇順（文字列）', value)}${option('true', '降順（文字列）', value)}</select>`
          break
        default:
          if (
            key === 'name' ||
            (key === 'value' && ['filter', 'add'].includes(op)) ||
            (op === 'unpivot' && key !== 'key')
          )
            control = `<input name="${key}" value="${esc(value)}" ${key === 'name' ? 'required' : ''}>`
          else control = `<select name="${key}">${optionList(before.columns, value)}</select>`
      }
      return field(labels[key], control)
    })
    $('#step-fields').innerHTML = fields.join('')
    if ($('#other-source')) $('#other-source').onchange = controls
  }
  modal(
    index === plan.steps.length ? '変換手順を追加' : '変換手順を編集',
    field(
      '操作',
      `<select id="step-type" name="op">${Object.entries(ops)
        .map(([k, v]) => option(k, v[0], original.op))
        .join('')}</select>`,
    ) + '<div id="step-fields"></div>',
    '反映する',
    async (form) => {
      const step = Object.fromEntries(form)
      if (step.op === 'select') step.columns = form.getAll('columns')
      if (step.op === 'sort') step.descending = step.descending === 'true'
      const steps = plan.steps.slice(0, index).concat(step)
      await api('transform', { sources: work.sources, plan: { ...plan, steps } })
      plan.steps[index] = step
      await refresh()
    },
  )
  $('#step-type').onchange = controls
  controls()
}
function reorder(el, delta) {
  const i = Number(el.dataset.index)
  const steps = work[side].plan.steps
  const [step] = steps.splice(i, 1)
  if (delta) steps.splice(i + delta, 0, step)
  return refresh()
}

function showSources() {
  const list = Object.entries(work.sources)
    .map(([key, source]) => {
      const attr = `data-source="${esc(key)}"`
      return `<div class="pair book-line"><div><b>${esc(key)}</b>
      <small>${source.rows.length} 行 ・ ${source.columns.length} 列 ${handles.has(key) ? '・ 連携中' : ''}</small></div>
      <div class="actions">${button('edit-source', '表を編集', 'edit', 'small', attr)}
      ${button('replace-source', '差し替え', 'refresh', 'small', attr)}</div></div>`
    })
    .join('')
  modal(
    '元の表',
    list + '<p class="hint">結合や追加で参照する表も変更できます。保存済みの台帳には影響しません。</p>',
  )
}

async function reloadSources(auto = false) {
  if (reading || s.page !== 'data' || !handles.size || $('#dialog[open]')) return
  const token = generation
  const current = () => token === generation && s.page === 'data' && (!auto || automatic)
  reading = true
  $('#link-state').textContent = '更新を確認しています…'
  try {
    const next = await refreshSources(work.sources, new Map(handles), async (handle) =>
      sheetsFrom(await handle.getFile(), handle),
    )
    if (!current()) return
    if (next === work.sources) {
      linkError = ''
      if (!auto) notify('連携元の表に変更はありません。')
      return
    }
    for (const key of Object.keys(sides)) {
      const plan = work[key].plan
      if (plan.source) await api('transform', { sources: next, plan })
      if (!current()) return
    }
    if (preview) await api('preview', { recipe: { ...recipe(), sources: next } })
    if (!current() || $('#dialog[open]')) return
    work.sources = next
    linkError = ''
    await refresh()
    notify('連携元の変更を反映しました。作成前にもう一度集計してください。')
  } catch (e) {
    if (!current()) return
    invalidate()
    linkError = '更新できなかったため前の表を表示しています。' + e.message
  } finally {
    reading = false
    const status = $('#link-state')
    if (status) status.textContent = linkError
  }
}

window.addEventListener('focus', () => {
  if (automatic) reloadSources(true).catch(fail)
})

export const dataActions = {
  'example-recipe': () =>
    modal(
      '店舗別の売上と入金を試す',
      '<p>4つの表を使い、金額の変換、ピボット、集計、取引先との結合などを順に確認できます。各手順の虫眼鏡で途中の結果を表示します。</p><p class="hint">編集中の表と手順を例に置き換えます。保存した台帳は変わりません。</p>',
      '例を開く',
      async () => {
        const example = await api('example_recipe')
        resetData(true)
        work = example
        name = '店舗別の売上と入金'
        await refresh()
      },
    ),
  'show-step': async (el) => {
    const count = Number(el.dataset.index) + 1
    const plan = work[side].plan
    const result = await api('transform', {
      sources: work.sources,
      plan: { ...plan, steps: plan.steps.slice(0, count) },
    })
    modal(
      '手順 ' + count + '　' + ops[plan.steps[count - 1].op][0],
      '<p class="hint">' +
        result.rows.length +
        ' 行 ・ ' +
        result.columns.length +
        ' 列' +
        (result.rows.length > 12 ? '（先頭12行）' : '') +
        '</p>' +
        gridTable(result),
    )
  },
  'list-sources': showSources,
  'add-source': () => importTables(),
  'replace-source': (el) => {
    close()
    importTables(el.dataset.source || work[side].plan.source)
  },
  'link-source': async () => {
    const draft = work
    let files
    try {
      files = await window.showOpenFilePicker({
        multiple: true,
        types: [{ description: '表データ', accept: { 'application/octet-stream': EXT.split(',') } }],
      })
    } catch (e) {
      if (e.name === 'AbortError') return
      throw e
    }
    const sheets = []
    for (const file of files) sheets.push(...(await sheetsFrom(await file.getFile(), file)))
    if (draft !== work) return
    await addTables(sheets)
    notify('連携したファイルを再読込できます。自動更新はチェックを入れると有効になります。')
  },
  'reload-source': () => reloadSources(),
  'input-source': () => inputSource(),
  'edit-source': (el) => inputSource(el.dataset.source || work[side].plan.source),
  'add-step': () => editStep(work[side].plan.steps.length),
  'edit-step': (el) => editStep(Number(el.dataset.index)),
  'clear-steps': () => {
    work[side].plan.steps = []
    return refresh()
  },
  'up-step': (el) => reorder(el, -1),
  'down-step': (el) => reorder(el, 1),
  'remove-step': (el) => reorder(el, 0),
  side: (el) => {
    side = el.dataset.side
    return refresh()
  },
  'grid-csv': () => download('download_grid', { grid, format: 'csv' }, sides[side] + '.csv'),
  'grid-xlsx': () => download('download_grid', { grid, format: 'xlsx' }, sides[side] + '.xlsx'),
  'read-recipe': () =>
    modal(
      'JSON を開く',
      field(
        'ファイルの種類',
        '<select name="kind"><option value="recipe">元の表と変換手順</option><option value="job">入力 JSON（Job）</option></select>',
      ) + field('JSON ファイル', '<input type="file" required accept=".json" name="file">'),
      '開く',
      async (form) => {
        const file = form.get('file')
        const value = await readJSON(file)
        const loaded = form.get('kind') === 'job' ? await api('from_job', { job: value }) : value
        await api('preview', { recipe: loaded })
        resetData(true)
        work = loaded
        name = file.name.replace(/\.json$/i, '')
        await refresh()
      },
    ),
  'save-work': async () => {
    const value = recipe()
    await api('preview', { recipe: value })
    saveJSON(value, name + '_recipe.json')
  },
  setup: () => {
    $('#new-name').focus({ preventScroll: true })
    $('.create-book').scrollIntoView({ block: 'center' })
    $('#new-name').select()
  },
  'preview-job': async () => {
    if (reading) throw Error('連携元の更新が完了してから集計してください。')
    const token = generation
    const result = await api('preview', { recipe: recipe() })
    if (token !== generation || s.page !== 'data') return
    preview = result
    $('#job-preview').innerHTML = previewHTML()
    $('#job-preview').scrollIntoView({ block: 'nearest' })
  },
  'create-job': async () => {
    if (reading) throw Error('連携元の更新が完了してから台帳を作成してください。')
    if (!preview) return
    const result = await api('create', { name, recipe: recipe() })
    await s.openBook(result.id)
    notify('新しい台帳を作成しました。')
  },
}
export function dataChange(el) {
  if (el.id === 'auto-reload') automatic = el.checked
  if (el.id === 'source-name') {
    const source = el.value
    const change = () => {
      chooseSource(side, source)
      return refresh()
    }
    if (!work[side].plan.steps.length) return change()
    el.value = work[side].plan.source
    modal(
      '使用する表を変更',
      '<p>' +
        sides[side] +
        'の変換手順をクリアし、列の指定もやり直します。現在の手順でデータだけを更新するには「差し替え」を使ってください。</p>',
      '表を変更',
      change,
    )
  }
  if (el.dataset.mapping) {
    work[side][el.dataset.mapping] = el.value
    invalidate()
  }
}
document.addEventListener('input', ({ target }) => {
  if (s.page !== 'data' || !work) return
  if (target.id === 'new-name') name = target.value
  if (target.id === 'minimum') {
    work.query.min_yen = target.value
    invalidate()
  }
  if (target.id === 'threshold') {
    work.rule.executive_at = target.value
    invalidate()
  }
})
