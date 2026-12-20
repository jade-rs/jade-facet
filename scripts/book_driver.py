import json
import subprocess
import sys
import tempfile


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
    json.dump(replay(json.load(sys.stdin), directory), sys.stdout)
