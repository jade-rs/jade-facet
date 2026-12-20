import json
import subprocess
import sys
import tempfile


def run(*args):
    return subprocess.run([sys.argv[1], "book", *args], capture_output=True, text=True)


def replay(commands, directory):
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
            case _:
                raise ValueError(command)
        current = run("show", directory)
        current.check_returncode()
        view = json.loads(current.stdout)
        if result.returncode == 0:
            if json.loads(result.stdout) != view:
                raise ValueError("output differs from persisted book")
        elif result.returncode != 1 or result.stdout or not result.stderr:
            raise RuntimeError(result)
        observations.append({
            "accepted": result.returncode == 0,
            "revision": view["revision"],
            "confirmed": [{"payment": row["payment"], "sales": row["sales"]}
                          for row in view["confirmed"]],
            "available": [row["payment"] for row in view["remaining"] if row["candidates"]],
        })
    return observations


with tempfile.TemporaryDirectory() as directory:
    json.dump(replay(json.load(sys.stdin), directory), sys.stdout)
