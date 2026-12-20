module transform {
  type Grid = { columns: List[str], rows: List[List[str]] }
  type Step =
    | Append({ source: str })
    | Select({ columns: List[str] })
    | Rename({ column: str, name: str })
    | Trim({ column: str })
    | Add({ name: str, value: str })
    | Filter({ column: str, comparison: str, value: str })
    | Join({ source: str, left: str, right: str })
    | Group({ key: str, value: str })
    | Pivot({ key: str, attribute: str, value: str })
    | Unpivot({ key: str, attribute: str, value: str })
    | Sort({ column: str, descending: bool })

  var command: { input: Grid, other: Grid, steps: List[Step] }
  var observation: { ok: bool, grid: Grid }

  pure val empty = { columns: [], rows: [] }
  pure val amounts = {
    columns: ["id", "yen"], rows: [[" 02 ", "10"], ["1", "9"], ["02", "-3"], ["2", "10"]]
  }
  pure val trim = Trim({ column: "id" })
  pure val appendOther = Append({ source: "other" })
  pure val joinOther = Join({ source: "other", left: "id", right: "code" })
  pure val groupById = Group({ key: "id", value: "yen" })
  pure val toWide = Pivot({ key: "id", attribute: "month", value: "yen" })
  pure val toLong = Unpivot({ key: "id", attribute: "month", value: "yen" })
  pure val months = {
    columns: ["id", "month", "yen"],
    rows: [["02", "Feb", "9"], ["1", "Jan", "10"], ["02", "Jan", "-3"]]
  }
  pure val wide = { columns: ["id", "Feb", "Jan"], rows: [["02", "9", "-3"], ["1", "", "10"]] }

  action check(input: Grid, other: Grid, steps: List[Step], expected: Grid): bool = all {
    command' = { input: input, other: other, steps: steps },
    observation' = { ok: expected != empty, grid: expected },
  }

  run transformTest =
    check(amounts, empty, [], amounts)
    .then(check(amounts, { columns: ["yen", "id"], rows: [["3", "1"]] },
      [appendOther, trim, groupById],
      { columns: ["id", "yen"], rows: [["02", "7"], ["1", "12"], ["2", "10"]] }))
    .then(check(amounts, empty, [
      trim, Filter({ column: "yen", comparison: "ge", value: "10" }),
      Rename({ column: "id", name: "code" }), Add({ name: "unit", value: "JPY" }),
      Select({ columns: ["unit", "code"] }), Sort({ column: "code", descending: true })
    ], { columns: ["unit", "code"], rows: [["JPY", "2"], ["JPY", "02"]] }))
    .then(check(amounts, { columns: ["code", "city"], rows: [["02", "A"], ["02", "B"], ["2", "C"]] },
      [trim, joinOther], { columns: ["id", "yen", "city"], rows: [
        ["02", "10", "A"], ["02", "10", "B"], ["1", "9", ""],
        ["02", "-3", "A"], ["02", "-3", "B"], ["2", "10", "C"]
      ] }))
    .then(check(months, empty, [toWide], wide))
    .then(check(wide, empty, [toLong], { columns: months.columns, rows: [
      ["02", "Feb", "9"], ["02", "Jan", "-3"], ["1", "Feb", ""], ["1", "Jan", "10"]
    ] }))
    .then(check(amounts, empty, [Filter({ column: "id", comparison: "eq", value: "02" })],
      { columns: amounts.columns, rows: [["02", "-3"]] }))
    .then(check(months, months, [appendOther, toWide], empty))
    .then(check(amounts, months, [appendOther], empty))
    .then(check(amounts, empty, [Rename({ column: "id", name: "yen" })], empty))
    .then(check({ columns: amounts.columns, rows: [["a", "9223372036854775807"], ["a", "1"]] },
      empty, [groupById], empty))
    .expect(not(observation.ok))
}
