"""Regenerate each ITF without touching the reviewed traces, then replay on Facet."""
import argparse
import json
import os
import subprocess
import tempfile
from pathlib import Path


def verify(spec, tmp, output):
    name = spec.stem
    trace = spec.with_name(name + "Test.itf.json")
    generated = tmp / trace.name
    subprocess.run(["quint", "test", str(spec), "--match", "^" + name + "Test$",
                    "--seed", "1", "--out-itf", str(generated)], check=True, stdout=subprocess.PIPE)
    original = json.loads(trace.read_text())
    fresh = json.loads(generated.read_text())
    if not fresh["states"] or any(fresh[k] != original[k] for k in ("vars", "states")):
        raise SystemExit(f"{trace} differs from {spec}. Review the generated observations.")
    result = subprocess.run(["./scripts/conform.sh", name], stdout=subprocess.PIPE)
    if result.returncode:
        raise SystemExit(result.stdout.decode() or f"failed to replay {name}")
    report = json.loads(result.stdout)
    if (report["status"] != "passed" or report["divergences"] or
            report["matched"] != report["histories"] or not report["matched"]):
        raise SystemExit(f"failed to match {name}: {report}")
    if output:
        (output / f"{name}.json").write_bytes(result.stdout)
    print(f"{report['law']:<26} {len(fresh['states']):>3} steps", flush=True)
    return len(fresh["states"])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, help="directory for native Tenkei reports")
    args = parser.parse_args()
    if args.output:
        args.output.mkdir(parents=True, exist_ok=True)
    specs = sorted(Path("specs").glob("*.qnt"))
    names = {s.stem for s in specs}
    if not specs or names != {s.name.removesuffix("Test.itf.json") for s in Path("specs").glob("*Test.itf.json")}:
        raise SystemExit("expected one trace per specification")
    if base := os.environ.get("TENKEI_BASE"):
        files = list(Path(base).glob("*.json"))
        if not files or args.output and Path(base).resolve() == args.output.resolve():
            raise SystemExit("provide a separate, non-empty baseline directory")
        missing = {f.stem for f in files} - names
        if missing:
            raise SystemExit(f"missing baseline laws: {sorted(missing)}")
    with tempfile.TemporaryDirectory() as tmp:
        count = sum(verify(spec, Path(tmp), args.output) for spec in specs)
    print(f"{len(specs)} specifications, {count} steps matched")


if __name__ == "__main__":
    main()
