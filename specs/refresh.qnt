module refresh {
  type Cells = { goods: str, fee: str, paid: str }
  var command: { input: Cells, error: str }
  var observation: { ok: bool, changed: bool, cells: Cells, master: str, sourceReads: int }

  pure val old = { goods: "60000", fee: "40000", paid: "100000" }
  pure val revised = { goods: "60000", fee: "40001", paid: "100001" }
  pure val latest = { goods: "75000", fee: "35000", paid: "110000" }
  action init = all {
    command' = { input: old, error: "init" },
    observation' = { ok: true, changed: false, cells: old, master: "青葉商店", sourceReads: 0 },
  }

  action refreshFiles(input: Cells, error: str): bool = {
    val ok = error == ""
    all {
      command' = { input: input, error: error },
      observation' = {
        ok: ok, changed: ok and input != observation.cells,
        cells: if (ok) input else observation.cells, master: observation.master, sourceReads: 1,
      }
    }
  }

  run refreshTest = init
    .then(refreshFiles(old, ""))
    .then(refreshFiles(revised, "missing-sheet"))
    .then(refreshFiles(revised, ""))
    .then(refreshFiles(latest, "permission"))
    .then(refreshFiles(latest, "new-column"))
    .then(refreshFiles(revised, ""))
    .then(refreshFiles(latest, ""))
    .expect(observation.cells == latest and observation.master == "青葉商店")
}
