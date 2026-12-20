module balances {
  var command: { a: int, b: int, x: int, y: int, minimum: int }
  var observation: { group: str, sales: List[str], payments: List[str], due: int,
                     paid: int, matched: bool, executive: bool, rule_id: str }

  action compare(a: int, b: int, x: int, y: int, minimum: int): bool = {
    val due = (if (a >= minimum) a else 0) + (if (b >= minimum) b else 0)
    val paid = x + y
    val ids = (if (a >= minimum) ["A"] else []).concat(if (b >= minimum) ["B"] else [])
    all {
      command' = { a: a, b: b, x: x, y: y, minimum: minimum },
      observation' = { group: "G", sales: ids, payments: ["X","Y"], due: due,
        paid: paid, matched: ids != [] and due == paid, executive: due >= 1000000,
        rule_id: if (due >= 1000000) "threshold" else "below" },
    }
  }
  run balancesTest =
    compare(60000, 40000, 50000, 50000, 1)
    .then(compare(60000, 40000, 10000, 50000, 50000))
    .then(compare(0, 0, 0, 0, 0))
    .then(compare(0, 0, 0, 0, 1))
    .then(compare(100000, 900000, 500000, 499999, 1))
    .then(compare(100000, 899999, 500000, 500000, 1))
    .expect(observation.matched == false)
}
