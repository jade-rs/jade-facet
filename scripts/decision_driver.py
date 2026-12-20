import json
import subprocess
import sys
import tempfile
from pathlib import Path


def observe(directory, command):
    table = json.loads(Path("examples/approval-table.json").read_text())
    table["rows"][0]["through_yen"] = command["ordinary_end"]
    rules = directory / "rules.json"
    rules.write_text(json.dumps(table))
    job = directory / "job.json"
    job.write_text(json.dumps({
        "query": {"min_yen": 0},
        "rule": {"executive_at": 0},
        "sales": [{"id": "S", "group": "G", "yen": command["due"]}],
        "payments": [{"id": "P", "group": "G", "yen": command["paid"]}],
    }))
    check = subprocess.run([sys.argv[1], "check-table", rules], capture_output=True)
    if not check.stdout:
        raise RuntimeError(check.stderr)
    report = json.loads(check.stdout)
    if check.returncode != int(bool(report["issues"] or report["violations"])):
        raise ValueError("check-table exit status disagrees with report")
    result = subprocess.run([sys.argv[1], "decide", rules, job], capture_output=True)
    if report["issues"]:
        if result.returncode != 1 or result.stdout:
            raise ValueError("invalid table must fail without partial decisions")
        report["results"] = []
    else:
        result.check_returncode()
        report["results"] = [
            {"rule_id": row["rule_id"], "executive": row["executive"]}
            for row in json.loads(result.stdout)
        ]
    return report


with tempfile.TemporaryDirectory() as tmp:
    json.dump([observe(Path(tmp), command) for command in json.load(sys.stdin)], sys.stdout)
