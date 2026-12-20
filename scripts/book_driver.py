import json
import subprocess
import sys
import tempfile
import time
from pathlib import Path


def run(*args):
    return subprocess.run([sys.argv[1], "book", *args], capture_output=True, text=True)


def read(directory, action, *args):
    result = run(action, directory, *args)
    result.check_returncode()
    return json.loads(result.stdout)


def history(directory):
    log = read(directory, "history")
    if log["base_revision"] != 0:
        raise ValueError("new book lost its initial revision")
    return [
        {"revision": entry["revision"], "kind": entry["action"],
         "source": entry.get("source_revision", -1), "choices": entry["choices"]}
        for entry in log["entries"]
    ]


def audit(commands, directory):
    observations = []
    previous = []
    for command in commands:
        revision = str(command["revision"])
        actor = command["actor"]
        flags = ["--actor", actor] if actor else []
        start = time.time_ns() // 1_000_000
        match command["op"]:
            case "init":
                result = run("init", directory, "examples/confirmation.json")
            case "confirm":
                result = run("confirm", directory, revision, "examples/choices.json", *flags)
            case "cancel":
                result = run("cancel", directory, revision, "B01", *flags)
            case "restore":
                result = run("restore", directory, revision, "1", *flags)
            case _:
                raise ValueError(command)
        end = time.time_ns() // 1_000_000
        entries = read(directory, "history")["entries"]
        if entries[:len(previous)] != previous:
            raise ValueError("past audit record changed")
        for entry in entries[len(previous):]:
            if not start <= entry["audit"]["recorded_at_ms"] <= end:
                raise ValueError("timestamp outside the command interval")
        previous = entries
        observations.append({
            "accepted": result.returncode == 0,
            "revision": read(directory, "show")["revision"],
            "records": [{"kind": row["action"], "actor": row["audit"]["actor"] or ""}
                        for row in entries],
        })
    return observations


def replay(commands, directory):
    versions = {}
    observations = []
    for command in commands:
        revision = str(command["revision"])
        payment = command["payment"]
        match command["op"]:
            case "init":
                result = run("init", directory, "examples/confirmation.json")
            case "confirm":
                path = directory + "/choices.json"
                with open(path, "w") as choices:
                    json.dump([{"payment": payment, "sales": command["sales"]}], choices)
                result = run("confirm", directory, revision, path)
            case "cancel":
                result = run("cancel", directory, revision, payment)
            case "restore":
                result = run("restore", directory, revision, str(command["target"]))
            case _:
                raise ValueError(command)
        view = read(directory, "show")
        if result.returncode == 0:
            if json.loads(result.stdout) != view:
                raise ValueError("output differs from persisted book")
        elif result.returncode != 1 or result.stdout or not result.stderr:
            raise RuntimeError(result)
        observed = {
            "accepted": result.returncode == 0,
            "revision": view["revision"],
            "confirmed": [{"payment": row["payment"], "sales": row["sales"]}
                          for row in view["confirmed"]],
        }
        if "target" in command:
            observed["entries"] = history(directory)
            versions.setdefault(view["revision"], view)
        else:
            observed["available"] = [row["payment"] for row in view["remaining"] if row["candidates"]]
        observations.append(observed)
    for revision, expected in versions.items():
        if read(directory, "show", str(revision)) != expected:
            raise ValueError(f"changed historical view at revision {revision}")
    return observations


def checkpoint(commands, directory):
    path = Path(directory) / "book.json"
    baseline = Path(directory) / "reviewed.json"
    read(directory, "init", "examples/confirmation.json")
    empty = path.read_bytes()
    read(directory, "confirm", "0", "examples/choices.json", "--actor", "Sam")
    baseline.write_bytes(path.read_bytes())
    read(directory, "cancel", "1", "B01")
    extended = path.read_bytes()
    observations = []
    for case in commands:
        data = json.loads(extended)
        match case:
            case "identical":
                data = json.loads(baseline.read_bytes())
            case "extended" | "restored":
                pass
            case "actor_changed":
                data["history"][0]["audit"]["actor"] = "Lee"
            case "time_changed":
                data["history"][0]["audit"]["recorded_at_ms"] += 1
            case "input_changed":
                data["job"]["rule"]["executive_at"] += 1
            case "allocation_changed":
                first, second = data["history"][1]["previous"]
                first["sales"], second["sales"] = second["sales"], first["sales"]
                data["choices"] = [second]
            case "truncated":
                data = json.loads(empty)
            case _:
                raise ValueError(case)
        path.write_text(json.dumps(data))
        if case == "restored":
            read(directory, "restore", "2", "1")
        revision = read(directory, "show")["revision"]
        before = path.read_bytes()
        result = run("check", directory, baseline)
        if path.read_bytes() != before:
            raise ValueError("check modified the book")
        if result.returncode == 0:
            if json.loads(result.stdout) != {"checked_through": 1}:
                raise ValueError("wrong reference revision")
        elif result.returncode != 1 or result.stdout or not result.stderr:
            raise RuntimeError(result)
        observations.append({"accepted": result.returncode == 0, "revision": revision})
    return observations


def setup_comparison(directory):
    read(directory, "init", "examples/confirmation.json")
    read(directory, "confirm", "0", "examples/choices.json")
    read(directory, "cancel", "1", "B01")
    path = Path(directory) / "book.json"
    saved = path.read_bytes()
    return path, saved


def table_diff(commands, directory):
    path, saved = setup_comparison(directory)
    old = Path("examples/approval-table.json")
    renamed = json.loads(old.read_text())
    renamed["rows"][0]["id"] = "renamed"
    exception = json.loads(old.read_text())
    exception["rows"][-1]["from_yen"] = 1000001
    for matched in [False, True]:
        exception["rows"].append({
            "id": "exact" if matched else "exception", "matched": matched,
            "from_yen": 1000000, "through_yen": 1000000, "executive": matched,
        })
    tables = {"proposal": Path("examples/proposed-table.json")}
    for name, table in [("rename", renamed), ("exception", exception)]:
        tables[name] = Path(directory) / (name + ".json")
        tables[name].write_text(json.dumps(table))

    observations = []
    for command in commands:
        new = tables[command["scenario"]]
        revision = command["revision"]
        if revision == -1:
            report = json.loads(subprocess.check_output(
                [sys.argv[1], "diff-table", old, new, "examples/settlement.json"]
            ))
        else:
            report = read(directory, "diff-table", old, new, str(revision))
            if report.pop("revision") != revision:
                raise ValueError("wrong book revision")
        if path.read_bytes() != saved:
            raise ValueError("comparison changed the book")
        observations.append(report)
    return observations


def rule_diff(commands, directory):
    path, saved = setup_comparison(directory)
    proposal = Path(directory) / "rule.json"
    observations = []
    for command in commands:
        rule = {"executive_at": command["proposed"]}
        proposal.write_text(json.dumps(rule))
        revision = command["revision"]
        if revision == -1:
            output = subprocess.check_output(
                [sys.argv[1], "diff-rule", proposal, "examples/settlement.json"]
            )
            report = json.loads(output)
        else:
            report = read(directory, "diff-rule", proposal, str(revision))
            if report["revision"] != revision:
                raise ValueError("wrong book revision")
        if path.read_bytes() != saved or report["proposed"] != rule:
            raise ValueError("comparison changed the book or substituted another rule")
        observations.append({"changes": report["changes"], "affected": report["affected"]})
    return observations


with tempfile.TemporaryDirectory() as directory:
    commands = json.load(sys.stdin)
    driver = {"audit": audit, "checkpoint": checkpoint, "rule_diff": rule_diff,
              "table_diff": table_diff}.get(sys.argv[2], replay)
    json.dump(driver(commands, directory), sys.stdout)
