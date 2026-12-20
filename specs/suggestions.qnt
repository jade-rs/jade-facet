module suggestions {
  var command: { amounts: List[int], payment: int, minimum: int }
  var observation: { group: str, payment: str, paid: int, candidates: List[List[str]] }

  pure val ids = ["A01", "A02", "A03"]
  pure val subsets = [[0], [1], [2], [0, 1], [0, 2], [1, 2], [0, 1, 2]]

  action search(amounts: List[int], p: int, m: int): bool = {
    val matches = subsets.foldl([], (acc, xs) => {
      val eligible = xs.foldl(true, (ok, i) => ok and amounts[i] >= m)
      val total = xs.foldl(0, (sum, i) => sum + amounts[i])
      if (eligible and total == p)
        acc.append(xs.foldl([], (names, i) => names.append(ids[i])))
      else acc
    })
    all {
      command' = { amounts: amounts, payment: p, minimum: m },
      observation' = {
        group: "G1", payment: "B01", paid: p,
        candidates: matches,
      },
    }
  }

  run suggestionsTest =
    search([60000, 40000, 100000], 100000, 0)
    .then(search([60000, 40000, 100000], 100000, 40001))
    .then(search([60000, 40000, 100000], 200000, 0))
    .then(search([50000, 50000, 50000], 100000, 1))
    .then(search([0, 0, 0], 0, 0))
    .then(search([100, 200, 400], 200, 0))
    .then(search([100, 200, 400], 101, 0))
    .expect(observation.candidates == [])
}
