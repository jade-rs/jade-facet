import { $, state as s, esc, fmt, button, tool, tag, heading, field, option, modal, empty,
  api, download, revision, readJSON, saveJSON } from './common.js'

const titles={groups:'入金照合表',confirmed:'消込確定一覧'}
const columns={group:'グループ',sales:'売上 ID',payments:'入金 ID',due:'売上額',paid:'入金額',difference:'差額',matched:'照合',executive:'役員承認',rule_id:'ルール ID'}
const filters={all:'すべての行',unmatched:'不一致のみ',approval:'承認が必要な行のみ'}
const original=key=>({title:titles[key],filter:'all',columns:Object.keys(columns),note:'差額は入金額から売上額を引いた値です。役員承認は要否を示します。'})
let layouts, scope, token=0
export function resetReport(){
  layouts={groups:original('groups'),confirmed:original('confirmed')}
  scope='groups'
  token++
}
function params(format,layout=layouts[scope]){return {...revision(),format,scope,layout}}
function table(report, layout) {
  const money=i=>['due','paid','difference'].includes(layout.columns[i])
  const display=(v,i)=>{
    if(v==='') return ''
    if (money(i)) return fmt(v)
    if (layout.columns[i]==='matched') return tag(v,v==='一致'?'green':'orange')
    if (layout.columns[i]==='executive') return tag(v,v==='必要'?'orange':'neutral')
    return esc(v)
  }
  const row=values=>`<tr>${values.map((v,i)=>`<td class="${money(i)?'num':''}">${display(v,i)}</td>`).join('')}</tr>`
  return `<div class="scroll"><table class="report-table">
    <thead><tr>${report.columns.map((v,i)=>`<th class="${money(i)?'num':''}">${esc(v)}</th>`).join('')}</tr></thead>
    <tbody>${report.rows.map(row).join('')}</tbody>
    ${report.totals.some(Boolean)?`<tbody class="totals">${row(report.totals.map((v,i)=>layout.columns[i]==='group'?'合計':v))}</tbody>`:''}
  </table></div>`
}
async function refresh(){
  const id=++token
  const output=$('#sheet')
  const layout=layouts[scope]
  if(!output)return
  try {
    const report=await api('export',params('preview'))
    if (id!==token || !output.isConnected) return
    output.innerHTML=`<div class="sheet-brand"><strong>JADE FACET</strong><span>${esc(s.book.name)}　版 ${s.book.view.revision}</span></div>
      <div class="between report-title"><h2>${esc(report.title)}</h2><span class="muted">${filters[layout.filter]} ・ ${report.rows.length} 件</span></div>
      ${report.rows.length?table(report,layout):empty('指定した条件に合う取引はありません。')}
      <p class="hint">${esc(report.note)}</p>`
    $('#print').disabled=!report.rows.length
  }catch(e){output.innerHTML=empty(e.message)}
}
export function reportPage(){
  const buttons=['xlsx','csv','html'].map(format=>button('export',format==='xlsx'?'Excel':format.toUpperCase(),'download','','data-format="'+format+'"')).join('')
  queueMicrotask(refresh)
  return `<div class="nonprint">
    ${heading('帳票出力','表示している版とレイアウトで印刷、またはファイルに保存します。',buttons+button('print','印刷・PDF','print','primary','id="print" disabled'))}
    <div class="between report-tools"><div class="tabs isolated">${Object.entries(titles).map(([key,label])=>`<button data-action="scope" data-scope="${key}" aria-pressed="${scope===key}">${label}</button>`).join('')}</div>
      <div class="actions">${button('layout','レイアウトを編集','rules','small') }${button('save-layout','設定を保存','download','small') }${button('read-layout','設定を開く','upload','small')}</div>
    </div></div>
    <div class="panel paper" id="sheet" aria-live="polite">帳票を作成しています…</div>`
}
function customize() {
  const layout=layouts[scope]
  const order=[...new Set([...layout.columns,...Object.keys(columns)])]
  const list=order.map(key=>`<div class="row layout-column">
    <label class="row"><input type="checkbox" name="columns" value="${key}" ${layout.columns.includes(key)?'checked':''}>${columns[key]}</label>
    <div class="spacer"></div>${tool('column-up',columns[key]+'を上へ','up')}${tool('column-down',columns[key]+'を下へ','down')}
  </div>`).join('')
  modal('レイアウトを編集',
    field('帳票名',`<input name="title" maxlength="80" required value="${esc(layout.title)}">`)+
    field('表示する行',`<select name="filter">${Object.entries(filters).map(([k,v])=>option(k,v,layout.filter)).join('')}</select>`)+
    `<h3 class="layout-head">列の選択・並べ替え</h3><div class="columns">${list}</div>`+
    field('注記',`<textarea name="note" rows="2" maxlength="500">${esc(layout.note)}</textarea>`)+
    '<p class="hint">Excel と CSV には見出しと明細のみを出力します。</p>',
    'プレビューに反映',async form=>{
      const next={title:form.get('title'),filter:form.get('filter'),columns:form.getAll('columns'),note:form.get('note')}
      await apply(next)
    })
}
async function apply(layout) {
  if(!layout || !Array.isArray(layout.columns)) throw Error('表示する列を含むレイアウト設定を選んでください。')
  await api('export',params('preview',layout))
  layouts[scope]={filter:'all',note:'',...layout}
  s.render()
}
export const reportActions={
  'to-report':()=>{scope='groups';s.go('report')},
  scope:el=>{scope=el.dataset.scope;s.render()},
  layout:customize,
  'column-up':el=>{
    const row=el.closest('.layout-column')
    row.previousElementSibling?.before(row)
    el.focus()
  },
  'column-down':el=>{
    const row=el.closest('.layout-column')
    row.nextElementSibling?.after(row)
    el.focus()
  },
  'save-layout':()=>saveJSON(layouts[scope],titles[scope]+'_layout.json'),
  'read-layout':()=>modal('レイアウト設定を開く',field('レイアウト JSON','<input name="file" type="file" accept=".json" required>'),'開く',
    async form=>apply(await readJSON(form.get('file')))),
  export:el=>download('export',params(el.dataset.format),s.book.name+'_'+layouts[scope].title+'_版'+revision().revision+'.'+el.dataset.format),
  print:()=>window.print()
}
