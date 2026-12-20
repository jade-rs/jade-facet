"""Replay every ordering of three Studio operations from a fresh book using Tenkei."""
import itertools
import json
import os
import subprocess
import tempfile
from pathlib import Path


def main():
    operations = ["race", "retry", "cancel", "stale"]
    schedules = list(itertools.product(operations, repeat=3))
    model = Path("specs/concurrency.qnt").read_text().rstrip().removesuffix("}")
    target = Path(os.environ.get("CARGO_TARGET_DIR", "target")) / "debug" / "jade-facet"
    subprocess.run(["cargo", "build", "--locked", "--quiet", "--bin", "jade-facet"], check=True)
    with tempfile.TemporaryDirectory() as directory:
        tmp = Path(directory)
        cases = []
        for schedule in schedules:
            test = "_".join(schedule) + "Order"
            steps = "".join(f'.then(submit("{op}"))' for op in schedule)
            cases.append(f"  run {test} = init{steps}.expect(safe)")
        source = tmp / "concurrency.qnt"
        source.write_text(model + "\n".join(cases) + "\n}\n")
        subprocess.run(["quint", "test", str(source), "--match", "Order$", "--seed", "1",
                        "--out-itf", str(tmp / "{test}.itf.json")], check=True, stdout=subprocess.PIPE)
        args = [os.environ.get("TENKEI", "tenkei"), "conform", "facet.concurrency"]
        traces = sorted(tmp.glob("*Order.itf.json"))
        if len(traces) != len(schedules):
            raise SystemExit("Quint did not emit every history")
        for trace in traces:
            args.extend(["--trace", str(trace)])
        result = subprocess.run([*args, "--", "python3", "-B", "scripts/concurrency_driver.py", str(target)],
                                stdout=subprocess.PIPE)
        if result.returncode:
            raise SystemExit(result.stdout.decode() or "Tenkei failed")
        report = json.loads(result.stdout)
        if (report["status"] != "passed" or report["divergences"] or
                report["histories"] != len(schedules) or report["matched"] != len(schedules) or
                len(report["historyIds"]) != len(schedules)):
            raise SystemExit(f"not all orderings matched: {report}")
        print(result.stdout.decode().strip())


if __name__ == "__main__":
    main()
