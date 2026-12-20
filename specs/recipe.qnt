module recipe {
  var command: { amount: str, extra: str }
  var observation: { ok: bool, due: int, matches: List[str], approvals: List[str] }

  action trial(raw: str, extra: str, amount: int, fee: int): bool = {
    val valid = amount >= 0 and fee >= 0
    val total = amount + fee
    val sales = if (total == 100000) ["01"] else []
    val approval = if (total >= 1000000) ["01","02"] else ["02"]
    all {
      command' = { amount: raw, extra: extra },
      observation' = {
        ok: valid, due: if (valid) total else 0,
        matches: if (valid) sales else [], approvals: if (valid) approval else [],
      },
    }
  }

  run recipeTest =
    trial("¥60,000","40,000",60000,40000)
    .then(trial("　￥６０，０００ ","４００００円",60000,40000))
    .then(trial("60,00","40,000",-1,40000))
    .then(trial("60,000円","￥４０，００１",60000,40001))
    .then(trial("60,000.50","40000",-1,40000))
    .then(trial("999,999","1",999999,1))
    .then(trial("1,000,000","",1000000,-1))
    .then(trial("１億","50000",-1,50000))
    .then(trial("60000","0",60000,0))
    .then(trial("060000","040000",60000,40000))
    .expect(observation.matches == ["01"])
}
