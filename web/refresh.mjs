const sameRow = (previous, current) =>
  previous.length === current.length && previous.every((value, i) => value === current[i])

export async function refreshSources(sources, links, read) {
  const files = new Map()
  let next = sources
  for (const [key, { handle, name }] of links) {
    if (!files.has(handle)) files.set(handle, await read(handle))
    const sheet = files.get(handle).find(item => item.name === name)
    if (!sheet) throw Error('「' + name + '」が元のファイルにありません。')
    const { columns, rows } = sheet
    const previous = sources[key]
    if (!sameRow(previous.columns, columns)) {
      throw Error('「' + name + '」の列が変更されています。「差し替え」で列を確認してください。')
    }
    if (rows.length === previous.rows.length && rows.every((row, i) => sameRow(previous.rows[i], row))) continue
    if (next === sources) next = { ...sources }
    next[key] = { columns, rows }
  }
  return next
}
