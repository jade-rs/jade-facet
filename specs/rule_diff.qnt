module rule_diff {
  type Interval = { from_yen: int, through_yen: int, before: bool, after: bool }
  type Impact = { group: str, payment: str, due: int, before: bool, after: bool }
  var command: { proposed: int, revision: int }
  var observation: { changes: List[Interval], affected: List[Impact] }

  pure def impact(group: str, payment: str, due: int, old: int, limit: int): List[Impact] =
    if ((due >= old) == (due >= limit)) []
    else [{ group: group, payment: payment, due: due, before: due >= old, after: due >= limit }]

  action compare(rev: int, limit: int, changes: List[Interval]): bool = {
    val rows = if (rev == -1)
      impact("G1", "B01", 100000, 1000000, limit)
        .concat(impact("G2", "B02", 1000000, 1000000, limit))
    else if (rev == 0) []
    else {
      val b = impact("G1", "B02", 100000, 100000, limit)
      if (rev == 1) impact("G1", "B01", 100000, 100000, limit).concat(b) else b
    }
    all {
      command' = { proposed: limit, revision: rev },
      observation' = { changes: changes, affected: rows },
    }
  }

  pure val relax = [{ from_yen: 100000, through_yen: 100000, before: true, after: false }]
  run rule_diffTest =
    compare(-1, 1000000, [])
    .then(compare(-1, 1000001, [{ from_yen: 1000000, through_yen: 1000000, before: true, after: false }]))
    .then(compare(-1, 100000, [{ from_yen: 100000, through_yen: 999999, before: false, after: true }]))
    .then(compare(-1, 100001, [{ from_yen: 100001, through_yen: 999999, before: false, after: true }]))
    .then(compare(-1, 0, [{ from_yen: 0, through_yen: 999999, before: false, after: true }]))
    .then(compare(0, 100001, relax))
    .then(compare(1, 100001, relax))
    .then(compare(2, 100001, relax))
    .expect(observation.affected.length() == 1)
}
