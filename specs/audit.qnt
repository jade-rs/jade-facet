module audit {
  type Record = { kind: str, actor: str }
  var command: { op: str, revision: int, actor: str }
  var observation: { accepted: bool, revision: int, records: List[Record] }

  action init = all {
    command' = { op: "init", revision: 0, actor: "" },
    observation' = { accepted: true, revision: 0, records: [] },
  }

  action attempt(op: str, rev: int, actor: str, valid: bool, changes: bool): bool = {
    val ok = valid and rev == observation.revision
    val records = if (ok and changes)
      observation.records.append({ kind: op, actor: actor })
    else observation.records
    all {
      command' = { op: op, revision: rev, actor: actor },
      observation' = { accepted: ok, revision: records.length(), records: records },
    }
  }

  run auditTest = init
    .then(attempt("confirm", 0, "  ", false, true))
    .then(attempt("confirm", 0, "田中", true, true))
    .then(attempt("confirm", 1, "retry", true, false))
    .then(attempt("cancel", 0, "stale", true, true))
    .then(attempt("cancel", 1, "Lee", true, true))
    .then(attempt("restore", 2, "Sam", true, true))
    .then(attempt("restore", 3, "retry", true, false))
    .then(attempt("cancel", 3, "", true, true))
    .expect(observation.revision == 4 and observation.records[0].actor == "田中")
}
