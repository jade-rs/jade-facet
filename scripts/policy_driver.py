import json
import subprocess
import sys
import tempfile
from pathlib import Path


def replay(commands, directory):
    def run(action, *args):
        return subprocess.run([sys.argv[1], "book", action, directory, *args],
                              capture_output=True, text=True)

    def read(action, *args):
        result = run(action, *args)
        result.check_returncode()
        return json.loads(result.stdout)

    tables = {}
    for name in ("approval", "proposed"):
        table = json.loads(Path(f"examples/{name}-table.json").read_text())
        for row in table["rows"]:
            row.setdefault("matched", None)
        tables[name] = table
    gap = json.loads(Path("examples/approval-table.json").read_text())
    gap["rows"][0]["through_yen"] -= 1
    unsafe = {"rows": [{"id": "all", "from_yen": 0, "through_yen": 2**64 - 1,
                        "executive": False}]}
    inputs = {**tables, "gap": gap, "unsafe": unsafe}

    def policy(view):
        if "table" not in view:
            return "threshold"
        return next(name for name, table in tables.items() if view["table"] == table)

    path = directory / "book.json"
    versions = {}
    observations = []
    for command in commands:
        revision = str(command["revision"])
        op = command["op"]
        before = path.read_bytes() if path.exists() else None
        match op:
            case "init":
                result = run(op, "examples/confirmation.json")
            case "confirm":
                result = run(op, revision, "examples/choices.json")
            case "set-table":
                proposal = directory / "table.json"
                proposal.write_text(json.dumps(inputs[command["table"]]))
                result = run(op, revision, proposal, "--actor", "Sam")
                proposal.unlink()
            case "restore":
                result = run(op, revision, str(command["target"]))
            case _:
                raise ValueError(command)
        view = read("show")
        if result.returncode == 0:
            if json.loads(result.stdout) != view:
                raise ValueError("output differs from persisted book")
        elif result.returncode != 1 or result.stdout or not result.stderr:
            raise RuntimeError(result)
        if view["revision"] in versions or result.returncode:
            if before != path.read_bytes():
                raise ValueError("rejected or repeated command changed the book")
        versions.setdefault(view["revision"], view)
        entries = read("history")["entries"]
        observations.append({
            "accepted": result.returncode == 0,
            "revision": view["revision"],
            "table": policy(view),
            "executive": [row["executive"] for row in view["confirmed"]],
            "versions": [{"table": policy(versions[0]), "confirmed": False}] + [
                {"table": policy(entry), "confirmed": bool(entry["choices"])}
                for entry in entries
            ],
        })
    for revision, expected in versions.items():
        if read("show", str(revision)) != expected:
            raise ValueError(f"changed historical view at revision {revision}")
    return observations


with tempfile.TemporaryDirectory() as directory:
    json.dump(replay(json.load(sys.stdin), Path(directory)), sys.stdout)
