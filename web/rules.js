import {
  $,
  $$,
  state as s,
  MAX,
  esc,
  fmt,
  yen,
  amount,
  button,
  tool,
  tag,
  heading,
  option,
  field,
  approval,
  range,
  modal,
  api,
  download,
  importFile,
  readJSON,
  saveJSON,
  revision,
  historical,
  commit,
  icon,
  reducedMotion,
} from './common.js'

let draft,
  outcome,
  serial = 0,
  testVersion = 0
let testAmount = '100000',
  testMatch = 'true'
const inputs = ['id', 'from_yen', 'through_yen', 'matched', 'executive']
const matchText = (v) => (v == null ? '両方' : v ? '一致' : '不一致')
const toDraft = (row) => ({
  id: row.id,
  from_yen: String(row.from_yen),
  through_yen: row.through_yen == MAX ? '' : String(row.through_yen),
  matched: row.matched == null ? '' : String(row.matched),
  executive: String(row.executive),
})

export function resetRules() {
  testAmount = '100000'
  testMatch = 'true'
  draft = s.book.active.rows.map(toDraft)
  clear()
}
function clear() {
  serial++
  testVersion++
  outcome = null
}
function strictBool(value) {
  if (value === 'true' || value === 'false') return value === 'true'
  throw Error('判定列には true または false を指定してください。')
}
function readTable() {
  if (!draft.length) throw Error('ルールを1行以上入力してください。')
  const identifiers = new Map()
  function problem(index, key, text) {
    const input = $(`[data-rule="${index}"][data-key="${key}"]`)
    input?.setAttribute('aria-invalid', 'true')
    input?.focus()
    throw Error(text)
  }
  const rows = draft.map((row, i) => {
    if (!row.id.trim()) problem(i, 'id', i + 1 + '行目にルール ID を入力してください。')
    if (identifiers.has(row.id))
      problem(i, 'id', identifiers.get(row.id) + '行目と' + (i + 1) + '行目のルール ID が重複しています。')
    identifiers.set(row.id, i + 1)
    const through = row.through_yen.trim()
    const rule = {
      id: row.id,
      from_yen: amount(row.from_yen, i + 1 + '行目の下限'),
      through_yen: through ? amount(through, i + 1 + '行目の上限') : MAX,
      executive: strictBool(row.executive),
    }
    if (rule.from_yen > rule.through_yen)
      problem(
        i,
        'through_yen',
        i +
          1 +
          '行目の下限が上限を超えています。上限を ' +
          fmt(rule.from_yen) +
          ' 円以上にするか、下限を下げてください。',
      )
    if (row.matched !== '') rule.matched = strictBool(row.matched)
    return rule
  })
  return { rows }
}
function editRow(row, i) {
  const input = (k, name, numeric = false) =>
    `<input data-rule="${i}" data-key="${k}" aria-label="${i + 1}行目の${name}" value="${esc(row[k])}" ${numeric ? 'inputmode="numeric"' : ''} placeholder="${k === 'through_yen' ? '上限なし' : name}">`
  const select = (k, name, items) =>
    `<select data-rule="${i}" data-key="${k}" aria-label="${i + 1}行目の${name}">${items.map(([key, text]) => option(key, text, row[k])).join('')}</select>`
  return `<tr><td>${i + 1}</td><td>${input('id', 'ルール ID')}</td>
    <td>${input('from_yen', '下限', true)}</td><td>${input('through_yen', '上限', true)}</td>
    <td>${select('matched', '照合', [
      ['', '両方'],
      ['true', '一致'],
      ['false', '不一致'],
    ])}</td>
    <td>${select('executive', '役員承認', [
      ['true', '必要'],
      ['false', '不要'],
    ])}</td>
    <td>${tool('rule-delete', i + 1 + '行目を削除', 'trash', 'data-index="' + i + '"')}</td></tr>`
}

export function rulesPage() {
  const canApply = outcome?.ok && !historical()
  return `${heading('承認ルール', button('rule-import', '取り込み', 'upload') + button('rule-export', '書き出し', 'download'))}
    <div class="decision">
      <div class="between"><div class="row"><h2>決定表</h2>${tag(s.book.view.table ? '決定表を使用中' : 'しきい値を使用中', 'neutral')}</div>
        <div class="actions">${button('rule-current', '現行に戻す', null, 'small')}
        ${button('rule-example', '照合条件の例', null, 'small')}
        ${button('rule-limit', 'しきい値で作成', null, 'small')}</div></div>
      <div class="scroll"><table class="rule-editor"><thead><tr><th>#</th><th>ルール ID</th><th>下限（円）</th><th>上限（円）</th><th>照合</th><th>役員承認</th><th></th></tr></thead>
      <tbody>${draft.map(editRow).join('')}</tbody></table></div>
      <div class="between add-rule">${button('rule-add', '行を追加', 'plus', 'small')}<span class="muted">上下限の金額を含みます。上限を設けない場合は空欄にします。</span></div>
      <div class="bar verify-bar"><div><h3>100万円以上は役員承認が必要</h3><p class="hint">Z3 で条件の抜け・重複と、変更の影響を確認します。</p></div>
        <div class="actions">${button('rule-verify', '検証・影響を確認', 'shield', canApply ? '' : 'primary')}
         ${button('rule-apply', '台帳へ適用', null, canApply ? 'primary' : '', 'id="apply-policy" ' + (!canApply ? 'disabled' : ''))}</div>
      </div>
    </div>
    <div id="verification" aria-live="polite">${verification()}</div>
    <section class="test-rule">
      <h2>判定を試す</h2>
      <div class="quick-test">
        ${field('売上額（円）', `<input id="test-amount" inputmode="numeric" value="${esc(testAmount)}">`)}
        ${field('照合結果', `<select id="test-match">${option('true', '一致', testMatch)}${option('false', '不一致', testMatch)}</select>`)}
        ${button('rule-test', '判定する')}<output id="test-result"></output>
      </div>
    </section>`
}
function verification() {
  if (!outcome) return ''
  const { issues, violations, impact, ok, thresholdMessage } = outcome
  return `<section class="panel pad">
      <div class="row between"><h2>検証結果</h2>${ok ? tag('検証済み', 'green', 'done') : tag('適用できません', 'orange', 'alert')}</div>
      <div class="note ${ok ? '' : 'warn'}">${icon(ok ? 'shield' : 'alert')}<div>
      ${ok ? 'Z3 で全金額を検査しました。条件の抜け・重複・承認方針への違反はありません。' : ''}
      ${issues.map((x) => `<p>${x.rows.length ? '重複（' + x.rows.map(esc).join('・') + '）' : '条件の抜け'}　${matchText(x.matched)} ／ ${range(x)}</p>`).join('')}
      ${violations.map((x) => `<p>方針違反　${esc(x.row)} は ${fmt(x.yen)}円・${matchText(x.matched)}で役員承認が不要になります。</p>`).join('')}
      ${thresholdMessage ? `<p>${esc(thresholdMessage)}</p>` : ''}</div></div>
      ${impact ? changes(impact) : ''}
    </section>`
}
function changes({ changes, groups, confirmed }) {
  const table = (items, key, title) => `<h3>${title}　${items.length}件</h3>
    ${
      items.length
        ? `<div class="scroll"><table><thead><tr><th>${key === 'payment' ? '入金 ID' : '取引先'}</th><th>売上額</th><th>現行</th><th>変更後</th></tr></thead><tbody>
      ${items
        .map(
          (row) => `<tr><td>${esc(row[key])}</td><td>${yen(row.due)}</td>
        <td>${approval(row.before)} <code>${esc(row.before_id)}</code></td>
        <td>${approval(row.after)} <code>${esc(row.after_id)}</code></td></tr>`,
        )
        .join('')}</tbody></table></div>`
        : ''
    }`
  return `<div class="impacts">
    <h3>承認要否が変わる金額帯　<span class="accent tiny">Z3 で差分を検証済み</span></h3>
    ${
      changes.length
        ? changes
            .map(
              (c) => `<div class="pair"><span>${matchText(c.matched)}　${range(c)}</span>
      <div class="row">${approval(c.before)}${icon('arrow', 15)}${approval(c.after)}</div></div>`,
            )
            .join('')
        : '<p class="muted">現行と同じ判定です。</p>'
    }
    ${table(groups, 'group', '影響を受けるグループ')}
    ${table(confirmed, 'payment', '影響を受ける確定済み入金')}
    </div>`
}
function updateButtons(ok) {
  const allowed = ok && !historical()
  $('#apply-policy').disabled = !allowed
  $('#apply-policy').classList.toggle('primary', allowed)
  $('[data-action=rule-verify]').classList.toggle('primary', !allowed)
}
async function verify(thresholdMessage = '') {
  const table = readTable()
  const version = ++serial
  const verificationBox = $('#verification')
  verificationBox.innerHTML = '<p class="muted">Z3 で検査しています…</p>'
  updateButtons(false)
  outcome = null
  try {
    const { issues, violations } = await api('verify', { table })
    if (version !== serial) return
    const impact = issues.length ? null : await api('compare', { ...revision(), table })
    if (version !== serial) return
    outcome = {
      table,
      issues,
      violations,
      impact,
      ok: !issues.length && !violations.length,
      thresholdMessage,
    }
    if (s.page === 'rules') {
      $('#verification').innerHTML = verification()
      updateButtons(outcome.ok)
      $('#verification').scrollIntoView({
        behavior: reducedMotion.matches ? 'instant' : 'smooth',
        block: 'nearest',
      })
    }
  } catch (error) {
    if (version === serial) verificationBox.innerHTML = ''
    throw error
  }
}

function importRules() {
  modal(
    '決定表を取り込む',
    `<p>JSON または1表の Excel・CSV ファイルを選びます。</p>
    <p class="hint">列名は id、from_yen、through_yen、matched、executive です。matched の空欄は両方、真偽値は true または false です。</p>
    ${field('決定表', '<input name="file" type="file" accept=".json,.csv,.xlsx" required>')}`,
    '取り込む',
    async (form) => {
      const file = form.get('file')
      let rows
      if (file.name.toLowerCase().endsWith('.json')) {
        const table = await readJSON(file)
        if (!table || Object.keys(table).length !== 1 || !Array.isArray(table.rows))
          throw Error('決定表には rows を指定してください。')
        rows = table.rows.map((r, i) => {
          if (
            !r ||
            Object.keys(r).some((k) => !inputs.includes(k)) ||
            typeof r.id !== 'string' ||
            ![r.from_yen, r.through_yen].every((n) => typeof n === 'bigint' || Number.isSafeInteger(n)) ||
            typeof r.executive !== 'boolean' ||
            (r.matched != null && typeof r.matched !== 'boolean')
          )
            throw Error(
              i + 1 + '行目の項目を確認してください。金額は整数、判定は true または false で指定します。',
            )
          return toDraft(r)
        })
      } else {
        const sheets = await importFile(file)
        const [sheet] = sheets
        if (
          sheets.length !== 1 ||
          sheet.columns.length !== inputs.length ||
          !inputs.every((k) => sheet.columns.includes(k))
        )
          throw Error('決定表のシート数または列名を確認してください。')
        rows = sheet.rows.map((row) =>
          Object.fromEntries(inputs.map((k) => [k, row[sheet.columns.indexOf(k)]])),
        )
      }
      if (!rows.length || rows.length > 256) throw Error('1〜256行の決定表を選択してください。')
      for (const r of rows) {
        strictBool(r.executive)
        if (r.matched !== '') strictBool(r.matched)
      }
      draft = rows
      clear()
      s.render()
    },
  )
}

export const ruleActions = {
  'rule-add': () => {
    if (draft.length >= 256) throw Error('決定表は256行までです。')
    draft.push({
      id: 'rule-' + (draft.length + 1),
      from_yen: '0',
      through_yen: '',
      matched: '',
      executive: 'true',
    })
    clear()
    s.render()
    $$('.rule-editor input[data-key=id]').at(-1).select()
  },
  'rule-delete': (el) => {
    draft.splice(Number(el.dataset.index), 1)
    clear()
    s.render()
  },
  'rule-current': () => {
    resetRules()
    s.render()
  },
  'rule-example': () => {
    draft = s.home.table.rows.map(toDraft)
    clear()
    s.render()
  },
  'rule-limit': () =>
    modal(
      'しきい値で作成',
      `<p>入力額以上で承認が必要な決定表を作り、検証します。</p>
    ${field('承認が必要になる金額（円）', '<input inputmode="numeric" name="limit" required value="100000">')}`,
      '作成して検証',
      async (form) => {
        const value = amount(form.get('limit'))
        const result = await api('verify_rule', {
          current: s.book.job.rule,
          proposed: { executive_at: value },
        })
        const note = result.change
          ? '初期しきい値との差分は ' + range(result.change) + ' です。'
          : '初期しきい値と同じ判定です。'
        draft = result.table.rows.map(toDraft)
        clear()
        s.render()
        await verify(note)
      },
    ),
  'rule-import': importRules,
  'rule-export': () =>
    modal(
      '決定表を書き出す',
      field(
        'ファイル形式',
        '<select name="format"><option value="json">JSON</option><option value="xlsx">Excel</option><option value="csv">CSV</option></select>',
      ),
      '保存',
      async (form) => {
        const format = form.get('format')
        const name = 'approval-table.' + format
        if (format === 'json') return saveJSON(readTable(), name)
        const grid = { columns: inputs, rows: draft.map((r) => inputs.map((key) => r[key])) }
        await download('download_grid', { grid, format }, name)
      },
    ),
  'rule-test': async () => {
    const token = ++testVersion
    const value = amount($('#test-amount').value)
    const matched = $('#test-match').value === 'true'
    const result = $('#test-result')
    result.textContent = ''
    const row = await api('evaluate', { table: readTable(), yen: value, matched })
    if (token !== testVersion) return
    result.innerHTML = `役員承認　${approval(row.executive)}　<code>${esc(row.id)}</code>`
  },
  'rule-verify': () => verify(),
  'rule-apply': () => {
    if (!outcome?.ok || historical()) return
    const { table, impact } = outcome
    modal(
      '承認ルールを台帳に適用',
      `<p>全 ${table.rows.length} 行の決定表を保存します。確定済みの ${impact.confirmed.length} 件で承認要否が変わります。適用前の状態は履歴から復元できます。</p>`,
      '適用する',
      () => commit({ action: 'policy', table }, '承認ルールを適用しました。'),
    )
  },
}
export function ruleChange(el) {
  if (el.matches('[data-rule]')) {
    const row = draft[Number(el.dataset.rule)]
    if (row[el.dataset.key] === el.value) return
    $$('[data-rule][aria-invalid]').forEach((input) => input.removeAttribute('aria-invalid'))
    row[el.dataset.key] = el.value
    clear()
    $('#verification').innerHTML = ''
    updateButtons(false)
  }
  if (el.id === 'test-amount') testAmount = el.value
  if (el.id === 'test-match') testMatch = el.value
  if (el.matches('[data-rule],#test-match,#test-amount')) {
    testVersion++
    $('#test-result').textContent = ''
  }
}
document.addEventListener('input', (e) => {
  if (s.page === 'rules') ruleChange(e.target)
})
