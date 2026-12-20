module layout {
  type Layout = { title: str, columns: List[str], filter: str, note: str }
  type Report = { title: str, columns: List[str], rows: List[List[str]], totals: List[str], note: str }
  var command: Layout
  var observation: Report

  pure val names = Map("group" -> "グループ", "sales" -> "売上ID", "payments" -> "入金ID",
    "due" -> "売上額（円）", "paid" -> "入金額（円）", "difference" -> "差額（円）",
    "matched" -> "照合", "executive" -> "役員承認", "rule_id" -> "ルールID")
  pure val sample = { title: "月次集計", columns: ["paid", "group", "difference"], filter: "all", note: "社内用" }
  pure val rejected = { title: "", columns: [], rows: [], totals: [], note: "" }

  action render(config: Layout, rows: List[List[str]], totals: List[str]): bool = all {
    command' = config,
    observation' = {
      title: config.title,
      columns: config.columns.foldl([], (labels, key) => labels.append(names.get(key))),
      rows: rows, totals: totals, note: config.note,
    }
  }
  action reject(config: Layout): bool = all { command' = config, observation' = rejected }

  run layoutTest =
    render(sample, [["110", "X", "10"], ["100", "Y", "0"], ["80", "Z", "-20"]], ["290", "", "-10"])
    .then(render(sample.with("filter", "unmatched"),
      [["110", "X", "10"], ["80", "Z", "-20"]], ["190", "", "-10"]))
    .then(render({ title: "承認依頼", columns: ["group", "matched", "due", "executive", "rule_id"],
      filter: "approval", note: "" },
      [["Y", "一致", "100", "必要", "review"], ["Z", "要確認", "100", "必要", "review"]],
      ["", "", "200", "", ""]))
    .then(render(sample.with("columns", ["payments", "sales", "rule_id"]),
      [["P1", "S1、S2", "pass"], ["P1", "S1、S2", "review"], ["P1", "S1、S2", "review"]], ["", "", ""]))
    .then(reject(sample.with("columns", [])))
    .then(reject(sample.with("columns", ["paid", "group", "paid"])))
    .then(reject(sample.with("columns", ["invalid"])))
    .then(reject(sample.with("filter", "invalid")))
    .then(reject(sample.with("title", " ")))
    .expect(observation == rejected)
}
