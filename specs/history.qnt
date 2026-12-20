module history {
  type Choice = { payment: str, sales: List[str] }
  type Entry = { revision: int, kind: str, source: int, choices: List[Choice] }
  var command: { op: str, revision: int, target: int, payment: str, sales: List[str] }
  var observation: {
    accepted: bool, revision: int, confirmed: List[Choice], entries: List[Entry]
  }

  pure val first = { payment: "B01", sales: ["A01", "A02"] }
  pure val second = { payment: "B02", sales: ["A03"] }
  pure val empty = { payment: "", sales: [] }

  action init = all {
    command' = { op: "init", revision: 0, target: -1, payment: "", sales: [] },
    observation' = { accepted: true, revision: 0, confirmed: [], entries: [] },
  }

  action apply(op: str, rev: int, target: int, choice: Choice,
               ok: bool, rows: List[Choice]): bool = {
    val changed = ok and rows != observation.confirmed
    val version = observation.revision + (if (changed) 1 else 0)
    val event = { revision: version, kind: op, source: target, choices: rows }
    all {
      command' = { op: op, revision: rev, target: target, payment: choice.payment, sales: choice.sales },
      observation' = {
        accepted: ok, revision: version,
        confirmed: if (changed) rows else observation.confirmed,
        entries: if (changed) observation.entries.append(event) else observation.entries,
      },
    }
  }

  action restore(rev: int, target: int): bool = {
    val valid = rev == observation.revision and target >= 0 and target <= rev
    val rows = if (valid and target > 0) observation.entries[target - 1].choices else []
    apply("restore", rev, target, empty, valid, rows)
  }

  run historyTest = init
    .then(apply("confirm", 0, -1, first, true, [first]))
    .then(apply("confirm", 1, -1, first, true, [first]))
    .then(apply("cancel", 1, -1, first, true, []))
    .then(apply("confirm", 2, -1, second, true, [second]))
    .then(restore(3, 1))
    .then(restore(3, 0))
    .then(restore(4, 5))
    .then(restore(4, 1))
    .then(restore(4, 0))
    .then(restore(5, 3))
    .then(restore(6, 4))
    .expect(observation.revision == 7 and observation.confirmed == [first])
}
