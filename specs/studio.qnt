module studio {
  type Result = { accepted: bool, revision: int, entries: int, paid: int, due: int,
                  rule: str, confirmed: List[str], approval: List[bool], available: List[str] }
  var command: { op: str, revision: int }
  var observation: Result

  pure val start = {
    accepted: true, revision: 0, entries: 0, paid: 100000, due: 100000,
    rule: "threshold", confirmed: [], approval: [], available: ["B01"]
  }
  pure val chosen = { ...start, revision: 1, entries: 1,
    confirmed: ["B01"], approval: [true], available: [] }
  pure val changed = { ...chosen, revision: 2, entries: 2, rule: "ordinary", approval: [false] }
  pure val released = { ...start, revision: 3, entries: 3, rule: "ordinary" }
  pure val restored = { ...chosen, revision: 4, entries: 4 }
  action step(op: str, revision: int, expected: Result): bool = all {
    command' = { op: op, revision: revision },
    observation' = expected,
  }
  run studioTest =
    step("import", 0, start)
    .then(step("confirm", 0, chosen))
    .then(step("confirm", 1, chosen))
    .then(step("policy", 1, changed))
    .then(step("restart", 2, changed))
    .then(step("report", 2, changed))
    .then(step("cancel", 1, { ...changed, accepted: false }))
    .then(step("cancel", 2, released))
    .then(step("restore", 3, restored))
    .then(step("recover", 4, restored))
    .then(step("report", 4, restored))
    .expect(observation.approval == [true])
}
