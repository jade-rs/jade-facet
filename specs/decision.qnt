module decision {
  type Issue = { matched: bool, from_yen: int, through_yen: int, rows: List[str] }
  type Violation = { row: str, yen: int, matched: bool }
  type Result = { rule_id: str, executive: bool }
  var command: { due: int, paid: int, ordinary_end: int }
  var observation: { issues: List[Issue], violations: List[Violation], results: List[Result] }

  action check(due: int, paid: int, end: int): bool = {
    val matched = due == paid
    val large = due >= 1000000
    val issues = if (end < 999999)
      [{ matched: true, from_yen: end + 1, through_yen: 999999, rows: [] }]
    else if (end >= 1000000)
      [{ matched: true, from_yen: 1000000, through_yen: end, rows: ["ordinary", "large"] }]
    else []
    val violations = if (end >= 1000000)
      [{ row: "ordinary", yen: 1000000, matched: true }]
    else []
    val id = if (large) "large" else if (matched) "ordinary" else "discrepancy"
    all {
      command' = { due: due, paid: paid, ordinary_end: end },
      observation' = {
        issues: issues, violations: violations,
        results: if (issues == []) [{ rule_id: id, executive: large or not(matched) }] else [],
      },
    }
  }

  run decisionTest =
    check(0, 0, 999999)
    .then(check(999999, 999999, 999999))
    .then(check(999999, 1000000, 999999))
    .then(check(1000000, 999999, 999999))
    .then(check(1000000, 1000000, 999999))
    .then(check(100, 100, 999998))
    .then(check(100, 101, 1000000))
    .then(check(1000001, 1000001, 1000002))
    .expect(observation.results == [])
}
