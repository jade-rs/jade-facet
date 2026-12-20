module checkpoint {
  var command: str
  var observation: { accepted: bool, revision: int }

  action compare(change: str, version: int, matches: bool): bool = all {
    command' = change,
    observation' = { accepted: matches, revision: version },
  }

  run checkpointTest =
    compare("identical", 1, true)
    .then(compare("extended", 2, true))
    .then(compare("actor_changed", 2, false))
    .then(compare("time_changed", 2, false))
    .then(compare("input_changed", 2, false))
    .then(compare("allocation_changed", 2, false))
    .then(compare("truncated", 0, false))
    .then(compare("restored", 3, true))
    .expect(observation.accepted)
}
