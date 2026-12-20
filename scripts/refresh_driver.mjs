import { readFileSync } from 'node:fs'
import { refreshSources } from '../web/refresh.mjs'

const commands = JSON.parse(readFileSync(0, 'utf8'))
const entries = (name,value)=>({name,columns:['yen'],rows:[[value]]})
const spreadsheet = {}
const payments = {}
const links = new Map([
  ['sales', { handle: spreadsheet, name: '売上' }],
  ['additional', { handle: spreadsheet, name: '手数料' }],
  ['deposits', { handle: payments, name: '入金' }],
])
const results=[]
let sources
for (const {input,error} of commands) {
  let ok=true, sourceReads=0, changed=false
  if(error==='init'){
    sources={
      sales: entries('売上',input.goods), additional: entries('手数料',input.fee),
      deposits: entries('入金',input.paid), master: {columns:['name'],rows:[['青葉商店']]},
    }
  }else{
    const read=async handle=>{
      if(handle===spreadsheet) {
        sourceReads++
        const sheets=[entries('売上',input.goods)]
        if(error!=='missing-sheet') sheets.unshift(entries('手数料',input.fee))
        return sheets
      }
      if(error==='permission') throw Error('access denied')
      const sheet=entries('入金',input.paid)
      if(error==='new-column') sheet.columns=['USD']
      return [sheet]
    }
    try{
      const updated=await refreshSources(sources,links,read)
      changed=updated!==sources
      sources=updated
    }catch{
      ok=false
    }
  }
  const first=key=>sources[key].rows[0][0]
  results.push({ok,changed,master:first('master'),sourceReads,
    cells:{goods:first('sales'),fee:first('additional'),paid:first('deposits')}})
}
process.stdout.write(JSON.stringify(results))
