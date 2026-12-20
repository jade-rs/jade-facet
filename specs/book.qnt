module book {
  type Request = { op: str, revision: int, payment: str, sales: List[str] }
  type Allocation = { payment: str, sales: List[str] }
  var command: Request
  var observation: {
    accepted: bool, revision: int, confirmed: List[Allocation], available: List[str]
  }

  pure val pair = ["A01", "A02"]
  pure val first = { payment: "B01", sales: pair }
  pure val second = { payment: "B02", sales: ["A03"] }
  pure val other = { payment: "B04", sales: ["A01"] }

  action step(op: str, rev: int, choice: Allocation, ok: bool, version: int,
              rows: List[Allocation], available: List[str]): bool = all {
    command' = { op: op, revision: rev, payment: choice.payment, sales: choice.sales },
    observation' = { accepted: ok, revision: version, confirmed: rows, available: available },
  }

  run bookTest =
    step("init", 0, first, true, 0, [], ["B01","B02","B03","B04"])
    .then(step("confirm", 0, first, true, 1, [first], ["B02"]))
    .then(step("confirm", 1, first, true, 1, [first], ["B02"]))
    .then(step("confirm", 1, second, true, 2, [first, second], []))
    .then(step("cancel", 1, first, false, 2, [first, second], []))
    .then(step("cancel", 2, first, true, 3, [second], ["B01","B04"]))
    .then(step("cancel", 3, first, false, 3, [second], ["B01","B04"]))
    .then(step("confirm", 3, other, true, 4, [second, other], []))
    .then(step("confirm", 4, first, false, 4, [second, other], []))
    .then(step("cancel", 4, other, true, 5, [second], ["B01","B04"]))
    .then(step("confirm", 5, first, true, 6, [first, second], []))
    .then(step("cancel", 2, first, false, 6, [first, second], []))
    .expect(observation.revision == 6)
}
