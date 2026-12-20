module concurrency {
  var command: { op: str, revision: int }
  var observation: { revision: int, entries: int, confirmed: int, candidates: int,
                     accepted: int, stale: int, refused: int, consistent: bool }

  action init = all {
    command' = { op: "init", revision: 0 },
    observation' = { revision: 0, entries: 0, confirmed: 0, candidates: 2,
                     accepted: 0, stale: 0, refused: 0, consistent: true },
  }

  action submit(op: str): bool = {
    val taken = observation.confirmed == 1
    val rev = observation.revision
    val old = op == "stale"
    val race = op == "race"
    val cancel = op == "cancel"
    val accepted = not(old) and (not(cancel) or taken)
    val chosen = if (accepted) not(cancel) else taken
    val writes = if (accepted and chosen != taken) 1 else 0
    all {
      command' = { op: op, revision: if (old) (if (rev > 0) rev - 1 else 1) else rev },
      observation' = {
        revision: rev + writes, entries: observation.entries + writes,
        confirmed: if (chosen) 1 else 0, candidates: if (chosen) 0 else 2,
        accepted: if (accepted) 1 else 0,
        stale: if (old or (race and not(taken))) 1 else 0,
        refused: if ((cancel and not(taken)) or (race and taken)) 1 else 0,
        consistent: true,
      },
    }
  }

  action step = any {
    submit("race"), submit("retry"), submit("cancel"), submit("stale")
  }

  val safe = all {
    observation.revision == observation.entries,
    observation.revision % 2 == observation.confirmed,
    observation.confirmed * 2 + observation.candidates == 2,
    observation.accepted <= 1,
    observation.accepted + observation.stale + observation.refused ==
      (if (command.op == "race") 2 else if (command.op == "init") 0 else 1),
    command.op == "stale" implies observation.revision != command.revision,
  }

  run concurrencyTest = init
    .then(submit("cancel"))
    .then(submit("stale"))
    .then(submit("race"))
    .then(submit("race"))
    .then(submit("retry"))
    .then(submit("stale"))
    .then(submit("cancel"))
    .then(submit("cancel"))
    .then(submit("retry"))
    .then(submit("cancel"))
    .then(submit("race"))
    .expect(safe and observation.revision == 5)
}
