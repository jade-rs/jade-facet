module table_diff {
  type Change = { matched: bool, from_yen: int, through_yen: int, before: bool, after: bool }
  type Impact = { group: str, payment: str, due: int, matched: bool,
    before: bool, after: bool, before_id: str, after_id: str }
  var command: { scenario: str, revision: int }
  var observation: { changes: List[Change], affected: List[Impact] }

  pure val proposal = [
    { matched: false, from_yen: 0, through_yen: 99999, before: true, after: false },
    { matched: true, from_yen: 100000, through_yen: 999999, before: false, after: true }
  ]
  pure def review(payment: str): Impact = {
    group: "G1", payment: payment, due: 100000, matched: true,
    before: false, after: true, before_id: "ordinary", after_id: "review"
  }
  action compare(scenario: str, rev: int, changes: List[Change], affected: List[Impact]): bool = all {
    command' = { scenario: scenario, revision: rev },
    observation' = { changes: changes, affected: affected },
  }

  run table_diffTest =
    compare("rename", -1, [], [])
    .then(compare("proposal", -1, proposal, [review("B01")]))
    .then(compare("exception", -1,
      [{ matched: false, from_yen: 1000000, through_yen: 1000000, before: true, after: false }],
      [{ group: "G2", payment: "B02", due: 1000000, matched: false,
         before: true, after: false, before_id: "large", after_id: "exception" }]))
    .then(compare("proposal", 0, proposal, []))
    .then(compare("proposal", 1, proposal, [review("B01"), review("B02")]))
    .then(compare("proposal", 2, proposal, [review("B02")]))
    .expect(observation.affected.length() == 1)
}
