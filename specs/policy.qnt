module policy {
  type Snapshot = { table: str, confirmed: bool }
  var command: { op: str, revision: int, table: str, target: int }
  var observation: {
    accepted: bool, revision: int, table: str, executive: List[bool], versions: List[Snapshot]
  }

  pure val confirmedYen = [60000 + 40000, 100000]
  pure val initial = { table: "threshold", confirmed: false }

  action init = all {
    command' = { op: "init", revision: 0, table: "", target: -1 },
    observation' = { accepted: true, revision: 0, table: initial.table, executive: [], versions: [initial] },
  }

  action apply(op: str, rev: int, table: str, target: int): bool = {
    val current = observation.versions[observation.revision]
    val valid = rev == observation.revision and
      (op != "restore" or (target >= 0 and target <= rev)) and
      (op != "set-table" or Set("approval", "proposed").contains(table))
    val updated = if (not(valid)) current
      else if (op == "restore") observation.versions[target]
      else if (op == "set-table") { ...current, table: table }
      else { ...current, confirmed: true }
    val versions = if (updated == current) observation.versions else observation.versions.append(updated)
    val matchedThreshold = if (updated.table == "approval") 1000000 else 100000
    all {
      command' = { op: op, revision: rev, table: table, target: target },
      observation' = {
        accepted: valid, revision: versions.length() - 1, table: updated.table,
        executive: if (updated.confirmed)
          [confirmedYen[0] >= matchedThreshold, confirmedYen[1] >= matchedThreshold] else [], versions: versions,
      },
    }
  }

  run policyTest = init
    .then(apply("confirm", 0, "", -1))
    .then(apply("set-table", 1, "gap", -1))
    .then(apply("set-table", 1, "unsafe", -1))
    .then(apply("set-table", 1, "approval", -1))
    .then(apply("set-table", 1, "approval", -1))
    .then(apply("set-table", 2, "approval", -1))
    .then(apply("set-table", 2, "proposed", -1))
    .then(apply("restore", 3, "", 2))
    .then(apply("restore", 4, "", 2))
    .then(apply("restore", 4, "", 1))
    .then(apply("restore", 5, "", 0))
    .then(apply("set-table", 6, "approval", -1))
    .then(apply("confirm", 7, "", -1))
    .then(apply("restore", 8, "", 0))
    .then(apply("restore", 9, "", 8))
    .expect(observation.revision == 10 and observation.executive == [false, false])
}
