import { readFileSync } from 'node:fs'
import { select } from '../web/selection.mjs'

const payments = Array.from({ length: 36 }, (_, i) => {
  const id = 'B' + String(i + 1).padStart(2, '0')
  const status = ['single', 'missing', 'many', 'done'][i] || 'single'
  const options = status === 'many' ? [['A04'], ['A05', 'A06']] : status === 'single' ? [['A01', 'A02']] : []
  const keywords =
    id.toLowerCase() + ' ' + (['青葉商店 a01 a02', '北辰工業 a03', '日向デザイン a04 a05 a06'][i] || '')
  return { id, options, keywords, status, done: status === 'done' }
})

let state
const commands = JSON.parse(readFileSync(0, 'utf8'))
const results = commands.map(({ event, value, index }) => {
  const change =
    event === 'start' ? {} : { [event]: ['move', 'page', 'candidate'].includes(event) ? index : value }
  state = select(payments, state, change)
  const { selected, page, candidate } = state
  return { selected, page, candidate }
})
process.stdout.write(JSON.stringify(results))
