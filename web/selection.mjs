export const perPage = 35

export function filtered(rows, { filter, search }) {
  const query = search.trim().toLocaleLowerCase()
  return rows.filter((row) => {
    if (filter === 'open' && row.done) return false
    if (filter === 'ready' && !row.options.length) return false
    if (['missing', 'done'].includes(filter) && row.status !== filter) return false
    return !query || row.keywords.includes(query)
  })
}

export function select(rows, previous = {}, change = {}) {
  const state = { filter: 'all', search: '', ...previous, ...change }
  const visible = filtered(rows, state)
  const last = visible.length - 1
  let offset = visible.findIndex((r) => r.id === state.selected)
  if (change.page != null) offset = change.page * perPage
  if (change.move != null) offset += change.move
  offset = Math.min(last, Math.max(0, offset))
  const row = visible[offset]
  const candidate = row && row.id === previous.selected && row.options[state.candidate] ? state.candidate : 0
  return {
    filter: state.filter,
    search: state.search,
    selected: row?.id || '',
    candidate,
    page: Math.max(0, Math.floor(offset / perPage)),
  }
}
