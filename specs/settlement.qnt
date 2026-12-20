module settlement {
  var command: { first: int, second: int, payment: int, minimum: int }
  var observation: { group: str, sales: List[str], payment: str, due: int, paid: int, matched: bool, executive: bool }

  action check(a: int, b: int, p: int, m: int): bool = {
    val left = a >= m
    val right = b >= m
    val total = (if (left) a else 0) + (if (right) b else 0)
    val ids = (if (left) ["A01"] else []).concat(if (right) ["A02"] else [])
    all {
      command' = { first: a, second: b, payment: p, minimum: m },
      observation' = {
        group: "G1", sales: ids, payment: "B01", due: total, paid: p,
        matched: (left or right) and total == p,
        executive: total >= 1000000,
      },
    }
  }

  run settlementTest =
    check(60000, 40000, 100000, 0)
    .then(check(60000, 40000, 100000, 60000))
    .then(check(60000, 40000, 0, 60001))
    .then(check(999999, 0, 999999, 1))
    .then(check(600000, 400000, 1000000, 0))
    .expect(observation.matched and observation.executive)
}
