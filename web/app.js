import {
  $, $$, state as s, esc, fmt, yen, total, delta, icon, button, tool, tag, heading, when,
  option, field, empty, approval, notify, fail, modal, close, api, download, readJSON,
  historical, revision, commit, saveJSON
} from './common.js'
import { dataPage, dataActions, dataChange, resetData } from './data.js'
import { rulesPage, ruleActions, ruleChange, resetRules } from './rules.js'

const pages = {
  data: 'データ準備', match: '入金照合', groups: 'グループ集計', rules: '承認ルール',
  report: '帳票出力', history: '変更履歴', archive: '台帳管理',
}
const statuses = {
  single: ['候補あり','blue','link'], many:['複数候補','purple','stack'],
  missing:['要確認','orange','alert'], done:['確定済み','green','done']
}
let selected = '', candidate = 0, filter = 'all', search = '', scope = 'groups', pageIndex = 0
let groupFilter = 'all'
const PER_PAGE = 35

function sidebar() {
  const item = key => `<a href="#${key}" ${s.page===key ? 'aria-current="page"' : ''}>${icon(key)}${pages[key]}</a>`
  return `<aside class="sidebar" id="side">
    <div class="brand"><img src="/icon.svg" width="34" height="34" alt=""><strong>Facet</strong><small>JADE</small></div>
    <nav aria-label="作業メニュー">
      <span class="nav-label">ワークスペース</span>
      ${['data','match','groups','rules','report'].map(item).join('')}
      <span class="nav-label">台帳</span>
      ${item('history')}${item('archive')}
    </nav>
    <div class="sidebar-foot">
      <button data-action="help">${icon('help')}使い方</button>
      <div class="local">${icon('lock',16)} この端末に保存</div>
    </div>
  </aside>
  <button id="shade" aria-label="メニューを閉じる" data-action="menu"></button>`
}

function toolbar() {
  return `<header class="topbar">
    ${tool('menu','メニュー','menu','id="menu"')}
    <div class="workspace">${icon('book')}<select id="workspace" aria-label="台帳を切り替え">${s.home.books.map(b=>option(b.id,b.name,s.book.id)).join('')}</select>${icon('down',15)}</div>
    <a class="version" href="#history">版 ${s.book.view.revision}</a>
    ${tool('refresh','最新版を読み込む','refresh')}
    <div class="spacer"></div>
    <button data-action="actor" class="actor">${icon('user',16)}<span>${esc(s.actor || '操作者を設定')}</span></button>
    ${button('new','新規台帳','plus','compact')}
  </header>`
}

function render() {
  const content = {match:matchPage, groups:groupsPage, data:dataPage, rules:rulesPage,
    report:reportPage, history:historyPage, archive:archivePage}[s.page]()
  document.title = pages[s.page]+' · '+s.book.name+' | Facet'
  const past = historical() ? `<div class="past">${icon('history')}版 ${s.book.view.revision} を表示中です。${button('refresh','最新版に戻る',null,'small')}${button('restore','この版を復元','undo','small primary')}</div>` : ''
  $('#app').innerHTML = `${sidebar()}<div class="workspace-main">${toolbar()}<main id="main" tabindex="-1">${past}${content}</main></div>`
  document.body.classList.remove('menu-open')
}
s.render = render

async function load(id,rev) {
  const book = await api('load',{id,revision:rev})
  const changed = s.book?.id !== id
  s.book = book
  localStorage.facetLast = id
  if (changed) {
    selected=''; filter='all'; search=''; pageIndex=0; groupFilter='all'
    resetData()
  }
  resetRules()
  candidate=0
  s.sales=new Map(book.job.sales.map(e=>[e.id,e]))
  s.groups=new Map(book.groups.map(row=>[row.group,row]))
  const pending=new Map(book.view.remaining.map(row=>[row.payment,row.candidates]))
  const confirmed=new Map(book.confirmed.map(row=>[row.payments[0],row]))
  s.payments = book.job.payments.map((row,i)=>{
    const options = pending.get(row.id) || []
    const done = confirmed.get(row.id)
    const status=done?'done':options.length>1?'many':options.length?'single':'missing'
    return {...row,i,options,done,status}
  })
  render()
}
s.load=load

async function openBook(id) {
  s.home=await api('home')
  s.page='match'
  history.replaceState(null,'','#match')
  await load(id)
  window.scrollTo(0,0)
}
s.openBook=openBook

function go(page) {
  if (s.page===page) render()
  else location.hash=page
}
s.go=go

function matchPage() {
  const rows=s.payments
  const done=rows.filter(r=>r.done)
  const flagged=rows.filter(r=>r.status==='missing')
  const ready=rows.length-done.length-flagged.length
  const count=rows.length
  const donePct=count?Math.round(done.length*100/count):0
  const summary = (label,value,tone,glyph,extra='')=>`<div class="metric">
    <span class="metric-icon ${tone}">${icon(glyph,19)}</span>
    <div><div class="caption">${label}</div><strong>${value}</strong>${extra}</div></div>`
  return `${heading('入金照合','入金ごとに売上の組み合わせを選び、消込を確定します。',button('bulk','一括確定を確認','done','primary',historical()||!unique().length?'disabled':''))}
    <div class="metrics">
      ${summary('入金総額',yen(total(rows,'yen')),'neutral','inbox',`<small>${count} 件</small>`)}
      ${summary('候補あり',ready,'blue','link','<small>件</small>')}
      ${summary('要確認',flagged.length,'orange','alert','<small>件</small>')}
      ${summary('確定済み',done.length,'green','done',`<small>/ ${count} 件</small><progress max="100" value="${donePct}" aria-label="確定済み ${donePct}%"></progress>`)}
    </div>
    <div class="match-layout">
      <div class="panel list-panel">
        <div class="list-tools">
          <div class="tabs" aria-label="入金の状態">${[['all','すべて'],['open','未確定'],['missing','要確認'],['done','確定済み']].map(([id,label])=>
            `<button data-action="filter" data-filter="${id}" aria-pressed="${filter===id}">${label}</button>`).join('')}</div>
          <label class="search">${icon('search',16)}<input type="search" id="search" placeholder="取引先・ID を検索" value="${esc(search)}" aria-label="取引先・ID を検索"></label>
        </div>
        <div id="list">${paymentList()}</div>
      </div>
      <div id="detail" class="panel inspector">${inspector()}</div>
    </div>`
}
function visiblePayments() {
  const text=search.trim().toLocaleLowerCase()
  return s.payments.filter(r=>(filter==='all'|| (filter==='open'?!r.done:r.status===filter)) &&
    [r.id,r.group,...s.groups.get(r.group).sales].some(v=>v.toLocaleLowerCase().includes(text)))
}
function paymentList() {
  const all=visiblePayments()
  const pages=Math.ceil(all.length/PER_PAGE)
  pageIndex=Math.max(0,Math.min(pageIndex,pages-1))
  const start=pageIndex*PER_PAGE
  const rows=all.slice(start,start+PER_PAGE)
  if(!rows.some(r=>r.id===selected)) { selected=rows[0]?.id || ''; candidate=0 }
  if(!rows.length) return empty('該当する入金がありません。')
  return `<div class="scroll"><table class="payments">
    <thead><tr><th>入金 ID</th><th>取引先</th><th class="num">入金額</th><th>状態</th><th></th></tr></thead>
    <tbody>${rows.map(r=>`<tr data-action="pick" data-index="${r.i}" class="${selected===r.id?'active':''}">
      <td><button class="row-btn" aria-pressed="${selected===r.id}" aria-label="${esc(r.id+' '+r.group)}">${esc(r.id)}</button></td>
      <td>${esc(r.group)}</td><td class="num">${yen(r.yen)}</td>
      <td>${tag(...statuses[r.status])}</td><td>${icon('right',14)}</td></tr>`).join('')}</tbody></table></div>
    <div class="list-foot"><span>${all.length} 件の入金</span>${pages>1?`${tool('prev','前のページ','left',!pageIndex?'disabled':'')}${pageIndex+1} / ${pages}${tool('next','次のページ','right',pageIndex===pages-1?'disabled':'')}`:''}</div>`
}
function selectedPayment() {return s.payments.find(r=>r.id===selected)}
function saleRows(ids) {
  return ids.map(id=>`<div class="pair"><span>${icon('report',15)}${esc(id)}</span><strong>${yen(s.sales.get(id).yen)}</strong></div>`).join('')
}
function inspector(){
  const r=selectedPayment()
  if(!r) return empty('左の一覧から入金を選択してください。')
  const g=s.groups.get(r.group)
  const disabled=historical()?'disabled':''
  const top=`<div class="detail-head"><span class="eyebrow">入金詳細</span>${tag(...statuses[r.status])}</div>
    <div class="detail-amount">${yen(r.yen)}</div>
    <div class="detail-name">${esc(r.group)}<span class="code">${esc(r.id)}</span></div>`
  if(r.done) return top+`<div class="rule"></div><h3>確定した売上</h3>${saleRows(r.done.sales)}
    <div class="pair"><span>役員承認</span>${approval(r.done.executive)}</div>
    <div class="pair"><span>適用ルール</span><code>${esc(r.done.rule_id)}</code></div>
    ${button('cancel','確定を取り消す','undo','wide',disabled)}`
  if(!r.options.length) {
    const used = new Set(s.book.confirmed.flatMap(x=>x.sales))
    const remaining = g.sales.filter(id=>!used.has(id))
    return top+`<div class="rule"></div><h3>未使用の売上</h3>
      ${saleRows(remaining) || '<p class="muted">使える売上がありません。</p>'}
      <div class="note warn">${icon('alert')}<div>金額が一致する候補はありません。<br>同じ取引先の売上を最大3件まで組み合わせて探します。</div></div>
      <div class="pair"><span>グループ全体の差額</span><strong>${signed(delta(g))}</strong></div>
      ${button('group-detail','グループの内訳を見る','groups','wide')}`
  }
  const opts=r.options.map((ids,i)=>`<label class="candidate ${i===candidate?'selected':''}">
    <span class="opt-title"><input type="radio" name="candidate" value="${i}" ${i===candidate?'checked':''}>候補 ${i+1}<span>${ids.length}件の売上</span></span>
    ${saleRows(ids)}
    <span class="sum"><span>売上合計</span><strong>${yen(r.yen)}</strong></span>
  </label>`).join('')
  return top+`<div class="rule"></div><div class="row between"><h3>照合候補 <small>${r.options.length}</small></h3>
    <span class="accent tiny">${icon('check',15)} 差額 ¥0</span></div>
    <div class="candidates">${opts}</div>
    ${button('confirm','この候補で確定','check','wide primary',disabled)}
    <p class="hint">確定した売上はほかの入金の候補から外れます。</p>`
}
function signed(value) {return (value>0n?'+':'')+fmt(value)+'円'}
function redrawList() {
  $('#list').innerHTML=paymentList()
  $('#detail').innerHTML=inspector()
}
function unique() {
  const counts=new Map()
  for(const r of s.payments) for(const ids of r.options) for(const id of ids)
    counts.set(id,(counts.get(id)||0)+1)
  return s.payments.filter(r=>r.options.length===1 && r.options[0].every(id=>counts.get(id)===1))
}
function bulk() {
  const rows=unique()
  const choices=rows.map(r=>({payment:r.id,sales:r.options[0]}))
  modal('一括確定の確認',`<p>候補が1つだけで、他の入金の候補と売上が重ならない ${rows.length} 件を確定します。</p>
    <div class="mini-list">${rows.map(r=>`<div class="pair"><div>${esc(r.group)}<small>${esc(r.id)} ・ ${esc(r.options[0].join(' + '))}</small></div><strong>${yen(r.yen)}</strong></div>`).join('')}</div>
    <div class="pair"><strong>合計</strong><strong>${yen(total(rows,'yen'))}</strong></div>`,
    rows.length+'件を確定',()=>commit({action:'confirm',choices},rows.length+'件を確定しました。'))
}
function showGroup(g) {
  const payments = s.book.job.payments.filter(p=>p.group===g.group)
  modal('グループの内訳',`<h3>${esc(g.group)}</h3>
    <div class="rule"></div><h3>売上</h3>${saleRows(g.sales)||'<p>売上なし</p>'}
    <div class="rule"></div><h3>入金</h3>${payments.map(p=>`<div class="pair"><span>${esc(p.id)}</span><strong>${yen(p.yen)}</strong></div>`).join('')||'<p>入金なし</p>'}
    <div class="rule"></div><div class="pair"><span>差額</span><strong>${signed(delta(g))}</strong></div>
    <div class="pair"><span>役員承認</span>${approval(g.executive)}</div>
    <div class="pair"><span>適用ルール</span><code>${esc(g.rule_id)}</code></div>`)
}
function groupsPage(){
  const groups=s.book.groups
  const visible=groups.filter(g=>groupFilter==='all'||(groupFilter==='mismatch'?!g.matched:g.executive))
  return `${heading('グループ集計','取引先別の合計額を比較します。合計の一致だけでは消込は確定しません。',button('to-report','帳票を開く','report'))}
    <div class="panel"><div class="bar">
      <div class="tabs">${[['all','すべて'],['mismatch','不一致'],['executive','承認が必要']].map(([key,label])=>
      `<button data-action="group-filter" data-filter="${key}" aria-pressed="${groupFilter===key}">${label}</button>`).join('')}</div>
      <span class="muted">${visible.length} グループ</span></div>
    ${statement(visible,true)}</div>`
}
function statement(rows,interactive=false) {
  if(!rows.length) return empty('対象の取引がありません。')
  return `<div class="scroll"><table class="report-table">
    <thead><tr><th>取引先</th><th>売上 ID</th><th>入金 ID</th><th class="num">売上額</th><th class="num">入金額</th><th class="num">差額</th><th>照合</th><th>役員承認</th><th>ルール</th></tr></thead>
    <tbody>${rows.map(r=>`<tr><td>${interactive?`<button class="text-link" data-action="inspect-group" data-group="${esc(r.group)}">${esc(r.group)}</button>`:esc(r.group)}</td>
      <td class="code">${r.sales.map(esc).join('<br>')||'—'}</td><td class="code">${r.payments.map(esc).join('<br>')||'—'}</td>
      <td class="num">${yen(r.due)}</td><td class="num">${yen(r.paid)}</td>
      <td class="num ${!r.matched?'negative':''}">${signed(delta(r))}</td>
      <td>${r.matched?tag('一致','green'):tag('要確認','orange')}</td>
      <td>${approval(r.executive)}</td><td class="code">${esc(r.rule_id)}</td></tr>`).join('')}</tbody>
    <tbody class="totals"><tr><td colspan="3">合計　${rows.length} 件</td><td class="num">${yen(total(rows,'due'))}</td><td class="num">${yen(total(rows,'paid'))}</td><td class="num">${signed(total(rows,'paid')-total(rows,'due'))}</td><td colspan="3"></td></tr></tbody>
    </table></div>`
}
function reportPage() {
  const rows=s.book[scope]
  const name=scope==='groups'?'入金照合表':'消込確定一覧'
  const exportButtons=['xlsx','csv','html'].map(format=>button('export',format==='xlsx'?'Excel':format.toUpperCase(),'download','','data-format="'+format+'"')).join('')
  return `<div class="nonprint">${heading('帳票出力','表示している版の判定を印刷、またはファイルに保存します。',exportButtons+button('print','印刷・PDF','print','primary'))}
    <div class="tabs isolated"><button data-action="scope" data-scope="groups" aria-pressed="${scope==='groups'}">入金照合表</button><button data-action="scope" data-scope="confirmed" aria-pressed="${scope==='confirmed'}">消込確定一覧</button></div></div>
    <div class="panel paper">
      <div class="sheet-brand"><strong>JADE FACET</strong><span>${esc(s.book.name)}　版 ${s.book.view.revision}</span></div>
      <h2>${name}</h2>
      ${statement(rows)}
      <p class="hint">差額は入金額から売上額を引いた値です。役員承認は要否を示します。</p>
    </div>`
}

const actionName={confirm:'消込の確定',cancel:'確定の取消',restore:'過去版の復元',policy:'承認ルールの変更',init:'台帳を作成'}
function historyPage() {
  const {history,view,latest}=s.book
  const rows=[{revision:history.base_revision,operation:{action:'init'},choices:[]},...history.entries].reverse()
  return `${heading('変更履歴','版を選ぶと、その時点の確定内容と承認ルールを確認できます。',button('refresh','最新版を読み込む','refresh'))}
    <div class="panel scroll"><table><thead><tr><th>版</th><th>操作</th><th>確定件数</th><th>操作者</th><th>日時</th><th></th></tr></thead>
    <tbody>${rows.map(row=>{
      const op=row.action||'init'
      const here=row.revision===view.revision
      return `<tr class="${here?'active':''}"><td><strong>版 ${row.revision}</strong> ${row.revision===latest?tag('最新','green'):''}</td>
        <td>${op==='init'&&row.revision!==0?'保存済みの開始版':actionName[op]}${op==='restore'?'（版 '+row.source_revision+'）':''}</td>
        <td>${op==='init'&&row.revision!==0?'—':row.choices.length+'件'}</td><td>${esc(row.audit?.actor||'—')}</td>
        <td>${when(row.audit?.recorded_at_ms)}</td><td>${here?tag('表示中','blue'):button('view','この版を見る',null,'small','data-rev="'+row.revision+'"')}</td></tr>`
    }).join('')}</tbody></table></div>
    <section class="panel pad"><div class="row between"><h2>版 ${view.revision} の確定内容</h2><a class="text-link" href="#rules">承認ルールを見る</a></div>
    ${statement(s.book.confirmed)}</section>`
}
function archivePage(){
  return `${heading('台帳管理','台帳ごとに元データと操作履歴をこの端末に保存します。',button('sample','サンプルを複製','copy')+button('new','新規台帳','plus','primary'))}
    <div class="grid2"><section class="panel pad"><h2>保存した台帳</h2>
    ${s.home.books.map(b=>`<div class="pair book-line"><span>${icon('book')}${esc(b.name)}<small class="code">${esc(b.id)}</small></span>
      ${b.id===s.book.id?tag('使用中','green'):button('switch','開く',null,'small',`data-id="${esc(b.id)}"`)}</div>`).join('')}</section>
    <section class="panel pad"><h2>バックアップと照合</h2>
      <p class="muted">「${esc(s.book.name)}」の最新版（版 ${s.book.latest}）を保存します。入力明細・確定内容・ルール・操作者を含むため、保管場所にご注意ください。</p>
      <div class="actions">${button('backup','台帳を保存','download','primary') }${button('checkpoint','保管した台帳と照合','shield')}</div>
      <div class="rule"></div><h3>別の台帳として読み込む</h3>
      <p class="muted">バックアップや CLI の book.json を開きます。作成済みの台帳は変更しません。</p>
      ${button('recover','バックアップを開く','upload')}
      <div class="rule"></div><h3>入力データ・変換手順</h3>
      <p class="muted">台帳のバックアップに変換前の表は含みません。手順を再利用する場合は、元の表と一緒に別途保存します。</p>
      <div class="actions">${button('job','入力 JSON','download') }${button('recipe-save','元の表と変換手順','download')}</div>
    </section></div>`
}
function help(){
  modal('Facet の使い方',`<ol class="guide">
    <li><b>入金照合</b><p>サンプルの B01 は売上 A01 と A02 の合計10万円に一致します。「この候補で確定」を押します。</p></li>
    <li><b>グループ集計</b><p>北辰工業は入金が1円不足しています。取引先名を押すと売上と入金の内訳が開きます。</p></li>
    <li><b>承認ルール</b><p>「10万円以上」を選んで検証すると、B01 の承認要否の変化を確認できます。台帳への適用には Z3 が必要です。</p></li>
    <li><b>帳票出力と履歴</b><p>確定一覧を Excel や PDF で保存できます。以前の版に戻すには変更履歴から版を選び、復元します。</p></li>
    <li><b>自分のデータを試す</b><p>データ準備で売上・入金を取り込み、列を選んで別の台帳を作ります。サンプルは台帳管理から何度でも複製できます。</p></li>
  </ol>`)
}

const actions={
  ...dataActions, ...ruleActions,
  close, help, dismiss:()=>{$('#toast').hidden=true},
  menu:()=>document.body.classList.toggle('menu-open'),
  actor:()=>modal('操作者を設定',field('履歴に記録する名前',`<input name="actor" value="${esc(s.actor)}" maxlength="80" placeholder="例　田中" autofocus>`)+
    '<p class="hint">このブラウザで次回以降の操作に使います。本人確認は行いません。空にすると未設定に戻ります。</p>',
    '保存',form=>{s.actor=form.get('actor').trim();localStorage.facetActor=s.actor;render()}),
  refresh:async()=>{s.home=await api('home');await load(s.book.id);notify('最新版を読み込みました。')},
  new:()=>{resetData(true);go('data')},
  switch:el=>openBook(el.dataset.id),
  sample:()=>modal('新しいサンプル台帳',field('台帳名','<input required name="name" maxlength="80" value="入金照合サンプル '+(s.home.books.length+1)+'">'),'作成',async form=>{
    const {id}=await api('create',{name:form.get('name'),recipe:s.home.sample})
    await openBook(id)
  }),
  filter:el=>{filter=el.dataset.filter; pageIndex=0; render()},
  prev:()=>{pageIndex--;redrawList()},
  next:()=>{pageIndex++;redrawList()},
  pick:el=>{
    selected=s.payments[Number(el.dataset.index)].id; candidate=0
    $$('.payments tr[data-index]').forEach(tr=>{
      tr.classList.toggle('active',tr===el)
      $('.row-btn',tr).setAttribute('aria-pressed',String(tr===el))
    })
    $('#detail').innerHTML=inspector()
    if(innerWidth<940) $('#detail').scrollIntoView({block:'start',behavior:'smooth'})
  },
  confirm:async()=>{
    const row=selectedPayment()
    const choice={payment:row.id,sales:row.options[candidate]}
    await commit({action:'confirm',choices:[choice]},row.id+' を確定しました。')
  },
  cancel:()=>{
    const payment=selected
    modal('確定を取り消す',`<p>${esc(payment)} の売上を解放し、再び候補に戻します。変更履歴は残ります。</p>`,
      '確定を取り消す',()=>commit({action:'cancel',payment},payment+' の確定を取り消しました。'),'danger')
  },
  bulk,
  'group-detail':()=>showGroup(s.groups.get(selectedPayment().group)),
  'inspect-group':el=>showGroup(s.groups.get(el.dataset.group)),
  'group-filter':el=>{groupFilter=el.dataset.filter;render()},
  'to-report':()=>{scope='groups';go('report')},
  scope:el=>{scope=el.dataset.scope;render()},
  export:el=>download('export',{...revision(),scope,format:el.dataset.format},
    s.book.name+'_'+(scope==='groups'?'入金照合表':'消込確定一覧')+'_版'+revision().revision+'.'+el.dataset.format),
  print:()=>window.print(),
  view:el=>load(s.book.id,Number(el.dataset.rev)),
  restore:()=>{
    const target=revision().revision
    modal('版 '+target+' を復元',`<p>版 ${s.book.latest} の確定内容と承認ルールを、版 ${target} の状態に戻します。現在の状態も履歴に残ります。</p>`,
      'この版を復元',()=>commit({action:'restore',target},'版 '+target+' を復元しました。'))
  },
  backup:()=>download('backup',{id:s.book.id},s.book.name+'_book.json'),
  job:()=>saveJSON(s.book.job,s.book.name+'_job.json'),
  'recipe-save':()=>download('recipe',{id:s.book.id},s.book.name+'_recipe.json'),
  recover:()=>modal('バックアップを開く',field('新しい台帳名','<input required name="name" maxlength="80" value="復元した台帳">')+
    field('台帳ファイル','<input type="file" name="book" accept=".json" required>'),'開く',async form=>{
    const {id}=await api('recover',{name:form.get('name'),book:await readJSON(form.get('book'))})
    await openBook(id)
  }),
  checkpoint:()=>modal('保管した台帳と照合','<p>保管時の版まで入力、承認ルール、確定内容、履歴が一致するかを確認します。</p>'+
    field('保管済みファイル','<input type="file" name="book" accept=".json" required>'),'照合',async form=>{
    const result=await api('check',{id:s.book.id,book:await readJSON(form.get('book'))})
    notify('版 '+result.checked_through+' まで一致しました。')
  })
}

document.addEventListener('click',async event=>{
  const control=event.target.closest('[data-action]')
  if(!control||control.disabled||control.dataset.busy) return
  const action=actions[control.dataset.action]
  if (!action) return
  event.preventDefault()
  control.dataset.busy='true'
  try {await action(control)}
  catch(error){fail(error)}
  finally{delete control.dataset.busy}
})
document.addEventListener('input',event=>{
  if (event.target.id==='search') {search=event.target.value;pageIndex=0; redrawList()}
})
document.addEventListener('change',async event=>{
  const el=event.target
  try {
    if (el.id==='workspace') await openBook(el.value)
    if (el.name==='candidate') {
      candidate=Number(el.value)
      $$('.candidate').forEach((e,i)=>e.classList.toggle('selected',i===candidate))
    }
    if (s.page==='data') await dataChange(el)
    if (s.page==='rules') await ruleChange(el)
  } catch(error) {fail(error)}
})
function page() {
  const next=location.hash.slice(1)
  return Object.hasOwn(pages,next)?next:'match'
}
window.addEventListener('hashchange',()=>{
  if(!s.book || location.hash==='#main') return
  s.page=page();render();window.scrollTo(0,0)
})
async function start() {
  s.page=page()
  s.home=await api('home')
  const book=s.home.books.find(b=>b.id===localStorage.facetLast) || s.home.books[0]
  await load(book.id)
}
start().catch(error=>{
  $('#app').innerHTML=`<div class="boot"><h1>台帳を開けません</h1><p>${esc(error.message)}</p><button class="btn" data-action="retry">再読み込み</button></div>`
  actions.retry=()=>location.reload()
})
