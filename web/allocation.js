import { $, state as s, api, revision, historical, esc, icon, yen, button, option, field, modal, commit, saveJSON, readJSON } from './common.js'

let version=0, validated
function invalidate(){
  version++
  validated=null
  const output=$('#allocation-result')
  if (!output) return
  output.innerHTML=''
  $('#dialog .feedback').hidden=true
  $('#allocation-commit').disabled=true
}

function choices(){
  const mode=$('#allocation-mode').value
  const confirmed=s.book.confirmed.map(row=>({payment:row.payments[0],sales:row.sales}))
  if(mode==='saved') return {confirmed,additional:[]}
  if(mode==='file') return {confirmed,additional:null}
  const payment=$('#allocation-payment').value
  if(!payment) throw Error('未確定の入金を選択してください。')
  const sales=[1,2,3].map(i=>$('#sale-'+i).value).filter(Boolean)
  return {confirmed,additional:[{payment,sales}]}
}

function populate(row,ids){
  const fields=$('#allocation-inputs')
  const mode=$('#allocation-mode').value
  if (mode==='saved') {
    fields.innerHTML=''
  } else if(mode==='file') {
    fields.innerHTML=field('追加する候補（choices.json）','<input type="file" id="allocation-file" accept=".json">')
  } else {
    const available=s.payments.filter(p=>!p.done)
    const selected=row&&!row.done?row:available[0]
    const list=available.map(r=>option(r.id,r.id+' ・ '+r.group+' ／ '+yen(r.yen),selected?.id)).join('')
    fields.innerHTML=field('未確定の入金',`<select id="allocation-payment">${list}</select>`)+
      [0,1,2].map(i=>field('売上 '+(i+1),`<select id="sale-${i+1}"><option value="">選択なし</option>
        ${s.book.job.sales.map(r=>option(r.id,r.id+' ・ '+r.group+' ／ '+yen(r.yen),ids?.[i])).join('')}</select>`)).join('')
  }
  invalidate()
}
export function inspectAllocation(row,ids){
  const pending=s.payments.find(r=>!r.done)
  const mode=pending?'add':'saved'
  modal('消込の割当を検証',`<p>版 ${revision().revision} の確定済み ${s.book.confirmed.length} 件と追加案をまとめて検査します。検証だけでは台帳は変わりません。</p>
    ${field('検証対象',`<select id="allocation-mode">
      ${pending?option('add','確定済み ＋ 入金1件の割当案',mode):''}
      ${option('saved','確定済みだけ',mode)}${option('file','確定済み ＋ JSON の割当案',mode)}</select>`)}
    <div id="allocation-inputs"></div>
    <div class="actions allocation-actions">${button('allocation-test','Z3 で検証','shield','primary')}
    ${button('allocation-commit','追加案を確定','check','','id="allocation-commit" disabled')}</div>
    <div id="allocation-result" role="status"></div>`)
  populate(row,ids)
  $('#allocation-mode').onchange=()=>populate(row,ids)
  $('#allocation-inputs').onchange=event=>{
    if(event.target.id==='allocation-payment'){
      const selected=s.payments.find(r=>r.id===event.target.value)
      populate(selected,selected?.options[0])
    }else invalidate()
  }
}

export const allocationActions={
  'allocation-test':async()=>{
    invalidate()
    const token=version
    const {confirmed,additional}=choices()
    const proposed=additional??await readJSON($('#allocation-file').files[0])
    if(!Array.isArray(proposed)) throw Error('入金 ID と売上 ID の配列を指定してください。')
    const all=confirmed.concat(proposed)
    const output=$('#allocation-result')
    output.textContent='Z3 で割当を検証しています…'
    let issues
    try {
      issues=(await api('allocations',{id:s.book.id,choices:all})).issues
    } finally {
      if(token===version) output.textContent=''
    }
    if(token!==version||!$('#dialog[open] #allocation-result')) return
    const success=issues.length===0
    const details=success?all.length+' 件を検査しました。重複割当・金額不一致・条件違反はありません。':issues.map(x=>esc(x.message)).join('<br>')
    $('#allocation-result').innerHTML=`<div class="note ${success?'':'warn'}">${icon(success?'done':'alert')}<span>${details}</span></div>
      ${success&&proposed.length?`<h3>追加する割当</h3>${proposed.map(p=>`<div class="pair"><b>${esc(p.payment)}</b><span>${p.sales.map(esc).join(' + ')}</span></div>`).join('')}`:''}`
    if(success&&proposed.length&&!historical()){
      validated=proposed
      $('#allocation-commit').disabled=false
    }
    $('#allocation-result').scrollIntoView({block:'nearest'})
  },
  'allocation-commit':async()=>{
    if(!validated||historical())return
    await commit({action:'confirm',choices:validated},'検証した割当を確定しました。')
    $('#dialog').close()
  },
  'save-choices':()=>saveJSON(s.book.confirmed.map(r=>({payment:r.payments[0],sales:r.sales})),s.book.name+'_choices.json')
}
