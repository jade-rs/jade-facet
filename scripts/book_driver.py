import json
import subprocess
import sys
import tempfile
import time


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


with tempfile.TemporaryDirectory() as directory:
    commands = json.load(sys.stdin)
    driver = audit if commands and "actor" in commands[0] else replay
    json.dump(driver(commands, directory), sys.stdout)
