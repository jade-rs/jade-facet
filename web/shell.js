import {
  $,
  state as s,
  esc,
  yen,
  icon,
  button,
  tool,
  option,
  historical,
  transition,
  fail,
} from './common.js'

export const pages = {
  data: 'データ準備',
  match: '入金照合',
  groups: 'グループ集計',
  rules: '承認ルール',
  report: '帳票出力',
  history: '変更履歴',
  archive: '台帳管理',
}
const compact = matchMedia('(max-width: 760px)')
const systemDark = matchMedia('(prefers-color-scheme: dark)')
const root = document.documentElement
const palette = $('#palette')
const cmd = /Mac|iPhone|iPad/.test(navigator.platform) ? '⌘' : 'Ctrl+'
const chosenTheme = () => localStorage.facetTheme || (systemDark.matches ? 'dark' : 'light')
root.dataset.theme = chosenTheme()
root.classList.toggle('collapsed', localStorage.facetCompact === 'yes')

function sidebar() {
  return `<aside class="sidebar" id="side">
    <div class="brand"><a href="#match" aria-label="Facet 入金照合"><img src="/icon.svg" width="26" height="26" alt=""><strong>Facet</strong></a>
    ${tool('collapse', 'メニューを畳む', 'panel', 'id="collapse"')}
    ${tool('menu', 'メニューを閉じる', 'x', 'id="side-close"')}</div>
    <nav aria-label="作業メニュー">${Object.entries(pages)
      .map(
        ([key, name]) =>
          `<a href="#${key}" aria-label="${name}" title="${name}" ${s.page === key ? 'aria-current="page"' : ''}>${icon(key, 17)}<span>${name}</span>${s.page === key ? '<i class="nav-marker"></i>' : ''}</a>`,
      )
      .join('')}</nav>
    <div class="sidebar-foot">
      <button data-action="help" title="使い方" aria-label="使い方">${icon('help', 17)}<span>使い方</span></button>
      <button data-action="actor" title="操作者を設定" aria-label="操作者を設定">
        <span class="avatar">${s.actor ? esc(Array.from(s.actor)[0]) : icon('user', 15)}</span><span class="actor-name">${esc(s.actor || '操作者を設定')}</span>${icon('down', 14)}</button>
    </div></aside>
    <button id="shade" tabindex="-1" aria-label="メニューを閉じる" data-action="menu"></button>`
}

function themeControl() {
  const dark = root.dataset.theme === 'dark'
  return tool('theme', dark ? 'ライトモードに切り替え' : 'ダークモードに切り替え', dark ? 'sun' : 'moon')
}
function toolbar() {
  return `<header class="topbar">
    ${tool('menu', 'メニュー', 'menu', 'id="menu" aria-controls="side" aria-expanded="false"')}
    ${tool('collapse', 'メニューを広げる', 'panel', 'id="expand"')}
    <label class="workspace">${icon('book', 16)}<span>${esc(s.book.name)}</span>${icon('switch', 14)}
      <select id="workspace" aria-label="台帳を切り替え">${s.home.books.map((b) => option(b.id, b.name, s.book.id)).join('')}</select>
    </label>
    <a class="version" href="#history" title="変更履歴">版 ${s.book.view.revision}</a>
    <div class="spacer"></div>
    <button data-action="find" aria-label="移動先を検索" aria-keyshortcuts="Meta+k Control+k" class="find">${icon('search', 16)}<span>検索</span><kbd>${cmd}K</kbd></button>
    ${tool('refresh', '最新版を読み込む', 'refresh')}
    ${themeControl()}
    ${s.page !== 'archive' ? tool('new', '新規台帳', 'plus') : ''}
  </header>`
}

export function renderPage(content) {
  const nav = $('.nav-marker')?.getBoundingClientRect()
  const current = $('main')?.dataset.page
  const previousTab = $('.tabs [aria-pressed=true]')?.getBoundingClientRect()
  const focused = document.activeElement?.closest('.tabs button')
  const past = historical()
    ? `<div class="past">${icon('history', 16)}<span>版 ${s.book.view.revision} を表示中</span>${button('refresh', '最新版に戻る', null, 'small') + button('restore', 'この版を復元', 'undo', 'small primary')}</div>`
    : ''
  document.title = pages[s.page] + ' · ' + s.book.name + ' | Facet'
  document.body.classList.remove('menu-open')
  $('#app').innerHTML =
    `${sidebar()}<div class="workspace-main">${toolbar()}<main id="main" tabindex="-1" data-page="${s.page}">${past}${content}</main></div>`
  const marker = $('.nav-marker')
  if (current && current !== s.page) {
    $('#main').focus({ preventScroll: true })
    const offset = nav.top - marker.getBoundingClientRect().top
    if (offset)
      transition(marker, [{ transform: `translateY(${offset}px)` }, { transform: 'translateY(0)' }], 230)
  }
  const tab = $('.tabs [aria-pressed=true]')
  if (current === s.page && previousTab && tab) {
    if (focused) tab.focus({ preventScroll: true })
    const offset = previousTab.left - tab.getBoundingClientRect().left
    if (offset)
      transition($('.tab-marker', tab), [
        { transform: `translateX(${offset}px)` },
        { transform: 'translateX(0)' },
      ])
  }
}

function toggleMenu(show = !document.body.classList.contains('menu-open')) {
  document.body.classList.toggle('menu-open', show)
  $('.workspace-main').inert = show
  $('#menu').setAttribute('aria-expanded', String(show))
  $(show ? '#side-close' : '#menu').focus({ preventScroll: true })
}

function changeTheme() {
  root.dataset.theme = localStorage.facetTheme = chosenTheme() === 'light' ? 'dark' : 'light'
  $('[data-action=theme]').outerHTML = themeControl()
  $('[data-action=theme]').focus({ preventScroll: true })
}
systemDark.addEventListener('change', () => {
  if (localStorage.facetTheme) return
  root.dataset.theme = chosenTheme()
  const toggle = $('[data-action=theme]')
  if (toggle) toggle.outerHTML = themeControl()
})
compact.addEventListener('change', () => {
  if (document.body.classList.contains('menu-open')) toggleMenu(false)
})

function openPalette() {
  if (document.body.classList.contains('menu-open')) toggleMenu(false)
  palette.innerHTML = `<label class="find-box">${icon('search', 19)}<input type="text" id="find-query" aria-label="移動先を検索" placeholder="画面、台帳、取引先、ID を検索" autocomplete="off" autofocus role="combobox" aria-expanded="true" aria-controls="results" aria-autocomplete="list"><kbd>esc</kbd></label>
    <div id="results" role="listbox" aria-label="移動先"></div><div class="find-foot"><kbd>↑</kbd><kbd>↓</kbd> 選択 <kbd>↵</kbd> 開く</div>`
  const query = $('#find-query')
  const results = $('#results')
  let choices, active
  function activate(index) {
    if (!choices.length) return
    const option = $('#result-' + index)
    $('[aria-selected=true]', results)?.setAttribute('aria-selected', 'false')
    active = index
    option.setAttribute('aria-selected', 'true')
    query.setAttribute('aria-activedescendant', option.id)
    option.scrollIntoView({ block: 'nearest' })
  }
  function update() {
    const needle = query.value.toLocaleLowerCase().trim()
    choices = Object.entries(pages)
      .filter(([, v]) => v.includes(needle))
      .map(([key, label]) => ({ key, label, action: () => s.go(key) }))
    if (needle) {
      for (const row of s.payments) {
        if (row.keywords.includes(needle))
          choices.push({
            key: 'match',
            label: row.group + '　' + row.id,
            note: yen(row.yen),
            action: () => s.revealPayment(row),
          })
        if (choices.length >= 30) break
      }
      for (const b of s.home.books) {
        if (b.name.toLocaleLowerCase().includes(needle))
          choices.push({ key: 'book', label: b.name, note: '台帳', action: () => s.openBook(b.id) })
        if (choices.length >= 40) break
      }
    }
    query.removeAttribute('aria-activedescendant')
    results.innerHTML =
      choices
        .map(
          ({ key, label, note }, i) =>
            `<button role="option" tabindex="-1" data-pos="${i}" id="result-${i}" aria-selected="false">${icon(key, 16)}<span>${esc(label)}</span><small>${esc(note)}</small></button>`,
        )
        .join('') || '<p class="muted">該当する項目がありません。</p>'
    activate(0)
  }
  async function choose(i) {
    if (!choices[i]) return
    palette.close()
    try {
      await choices[i].action()
    } catch (error) {
      fail(error)
    }
  }
  query.oninput = update
  query.onkeydown = (event) => {
    if (event.isComposing || !choices.length) return
    if (event.key === 'Enter') {
      event.preventDefault()
      choose(active)
    } else if (['ArrowUp', 'ArrowDown'].includes(event.key)) {
      event.preventDefault()
      activate((active + (event.key === 'ArrowDown' ? 1 : -1) + choices.length) % choices.length)
    }
  }
  results.onclick = (event) => {
    const el = event.target.closest('button')
    if (el) choose(Number(el.dataset.pos))
  }
  palette.showModal()
  update()
}

export const shellActions = {
  skip: () => $('#main').focus(),
  collapse: () => {
    const collapsed = root.classList.toggle('collapsed')
    localStorage.facetCompact = collapsed ? 'yes' : 'no'
    $(collapsed ? '#expand' : '#collapse').focus({ preventScroll: true })
  },
  menu: () => toggleMenu(),
  theme: changeTheme,
  find: openPalette,
}

document.addEventListener('keydown', (event) => {
  if (!s.book || event.isComposing || event.defaultPrevented) return
  if (event.key === 'Escape' && document.body.classList.contains('menu-open') && !$('dialog[open]'))
    toggleMenu(false)
  if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === 'k') {
    event.preventDefault()
    if (palette.open) palette.close()
    else if (!$('dialog[open]')) openPalette()
  }
})
for (const dialog of [palette, $('#sheet-detail')]) {
  dialog.addEventListener('click', (event) => {
    if (event.target === dialog && !dialog.matches(':hover')) dialog.close()
  })
}
