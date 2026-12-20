module allocation {
  type Entry = { id: str, group: str, yen: int }
  type Choice = { payment: str, sales: List[str] }
  var command: { query: { min_yen: int }, sales: List[Entry], payments: List[Entry], choices: List[Choice] }
  var observation: List[str]

  pure def pick(payment: str, sales: List[str]): Choice = { payment: payment, sales: sales }
  pure val pair = pick("P", ["A", "B"])
  pure val single = pick("Q", ["C"])

  action check(minimum: int, choices: List[Choice], errors: List[str]): bool = all {
    command' = {
      query: { min_yen: minimum },
      sales: [
        { id: "A", group: "north", yen: 60 },
        { id: "B", group: "north", yen: 40 },
        { id: "C", group: "north", yen: 100 },
        { id: "D", group: "south", yen: 100 },
        { id: "E", group: "north", yen: 0 },
      ],
      payments: [
        { id: "P", group: "north", yen: 100 },
        { id: "Q", group: "north", yen: 100 },
        { id: "R", group: "north", yen: 200 },
        { id: "S", group: "north", yen: 0 },
      ],
      choices: choices,
    },
    observation' = errors,
  }

  run allocationTest =
    check(0, [], [])
    .then(check(40, [pair, single], []))
    .then(check(0, [pick("R", ["C", "B", "A"])], []))
    .then(check(0, [pick("S", ["E"])], []))
    .then(check(0, [pick("S", [])], ["size"]))
    .then(check(0, [pick("R", ["A", "B", "C", "E"])], ["size"]))
    .then(check(0, [pick("X", ["A"])], ["unknown_payment"]))
    .then(check(0, [pick("P", ["X"])], ["unknown_sale"]))
    .then(check(41, [pair], ["minimum"]))
    .then(check(0, [pick("P", ["D"])], ["group"]))
    .then(check(0, [pick("P", ["A"])], ["amount"]))
    .then(check(0, [pick("R", ["C", "C"])], ["reused_sale"]))
    .then(check(0, [single, pick("P", ["C"])], ["reused_sale"]))
    .then(check(0, [pair, pick("P", ["C"])], ["reused_payment"]))
    .then(check(0, [pair, pair], ["reused_payment", "reused_sale", "reused_sale"]))
    .expect(observation.length() == 3)
}
