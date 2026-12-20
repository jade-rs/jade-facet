module interchange {
  var command: { yen: str, paid: str, minimum: int }
  var observation: { sales: List[List[str]], payments: List[List[str]], matched: bool, candidates: List[List[str]] }

  action roundtrip(yen: str, paid: str, minimum: int): bool = {
    val same = yen == paid and (yen != "0" or minimum == 0)
    all {
      command' = { yen: yen, paid: paid, minimum: minimum },
      observation' = {
        sales: [["001", "小川商会", yen]], payments: [["007", "小川商会", paid]],
        matched: same, candidates: if (same) [["001"]] else [],
      },
    }
  }

  run interchangeTest =
    roundtrip("100000", "100000", 1)
    .then(roundtrip("100000", "99999", 1))
    .then(roundtrip("0", "0", 0))
    .then(roundtrip("0", "0", 1))
    .then(roundtrip("9007199254740992", "9007199254740993", 1))
    .then(roundtrip("18446744073709551615", "18446744073709551615", 1))
    .expect(observation.matched and observation.candidates == [["001"]])
}
