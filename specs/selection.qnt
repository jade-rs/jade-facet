module selection {
  type Cursor = { selected: str, candidate: int, page: int }
  var command: { event: str, value: str, index: int }
  var observation: Cursor

  pure def at(id: str): Cursor = { selected: id, candidate: 0, page: 0 }
  action init = all {
    command' = { event: "start", value: "", index: 0 },
    observation' = at("B01")
  }
  action expectRow(event: str, value: str, index: int, expected: Cursor): bool = all {
    command' = { event: event, value: value, index: index },
    observation' = expected,
  }

  run selectionTest = init
    .then(expectRow("move", "", -1, at("B01")))
    .then(expectRow("selected", "B03", 0, at("B03")))
    .then(expectRow("candidate", "", 1, { selected: "B03", candidate: 1, page: 0 }))
    .then(expectRow("search", "日向", 0, { selected: "B03", candidate: 1, page: 0 }))
    .then(expectRow("search", "b02", 0, at("B02")))
    .then(expectRow("filter", "ready", 0, at("")))
    .then(expectRow("search", "", 0, at("B01")))
    .then(expectRow("move", "", 1, at("B03")))
    .then(expectRow("filter", "missing", 0, at("B02")))
    .then(expectRow("filter", "done", 0, at("B04")))
    .then(expectRow("filter", "open", 0, at("B01")))
    .then(expectRow("filter", "all", 0, at("B01")))
    .then(expectRow("page", "", 1, { selected: "B36", candidate: 0, page: 1 }))
    .then(expectRow("move", "", 1, { selected: "B36", candidate: 0, page: 1 }))
    .then(expectRow("move", "", -1, at("B35")))
    .then(expectRow("search", "A02", 0, at("B01")))
    .expect(observation == at("B01"))
}
