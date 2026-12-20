module confirmation {
  type Choice = { payment: str, sales: List[str] }
  type Open = { payment: str, candidates: List[List[str]] }
  type Snapshot = { confirmed: List[Choice], remaining: List[Open] }
  var command: Choice
  type Matched = { group: str, sales: List[str], payment: str, due: int, paid: int, matched: bool }
  type Pending = { group: str, payment: str, paid: int, candidates: List[List[str]] }
  var current: Snapshot
  var observation: { outcome: str, confirmed: List[Matched], remaining: List[Pending] }

  pure val pair = ["A01", "A02"]
  pure val single = ["A03"]
  pure val initial = {
    confirmed: [],
    remaining: [
      { payment: "B01", candidates: [single, pair] },
      { payment: "B02", candidates: [single, pair] },
      { payment: "B03", candidates: [["A02", "A03"]] },
      { payment: "B04", candidates: [["A01"]] },
    ],
  }
  pure val first = {
    confirmed: [{ payment: "B01", sales: pair }],
    remaining: [
      { payment: "B02", candidates: [single] },
      { payment: "B03", candidates: [] },
      { payment: "B04", candidates: [] },
    ],
  }
  pure val both = {
    confirmed: first.confirmed.append({ payment: "B02", sales: single }),
    remaining: [{ payment: "B03", candidates: [] }, { payment: "B04", candidates: [] }],
  }

  action attempt(id: str, ids: List[str], result: str, snapshot: Snapshot): bool = all {
    command' = { payment: id, sales: ids },
    current' = snapshot,
    observation' = {
      outcome: result,
      confirmed: snapshot.confirmed.foldl([], (rows, c) => rows.append({
        group: "G1", payment: c.payment, sales: c.sales, due: 100000, paid: 100000, matched: true,
      })),
      remaining: snapshot.remaining.foldl([], (rows, c) => rows.append({
        group: "G1", payment: c.payment, candidates: c.candidates,
        paid: if (c.payment == "B03") 140000 else if (c.payment == "B04") 60000 else 100000,
      })),
    },
  }
  action unchanged(id: str, ids: List[str], result: str): bool =
    attempt(id, ids, result, current)

  run confirmationTest =
    attempt("B01", ["A01"], "rejected", initial)
    .then(attempt("B01", ["A02", "A01"], "confirmed", first))
    .then(unchanged("B01", pair, "replayed"))
    .then(unchanged("B01", single, "rejected"))
    .then(unchanged("B03", ["A03", "A02"], "rejected"))
    .then(unchanged("B04", ["A01"], "rejected"))
    .then(unchanged("B02", pair, "rejected"))
    .then(attempt("B02", single, "confirmed", both))
    .then(unchanged("B01", pair, "replayed"))
    .expect(current.confirmed.length() == 2)
}
