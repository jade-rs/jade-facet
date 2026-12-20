"""Build a local macOS ZIP containing Facet Studio, Z3, examples and notices."""
import json
import os
import platform
import shutil
import subprocess
import tempfile
from pathlib import Path


BUNDLED_FILES = (
    "docs/allocation.md", "docs/formats.md", "docs/layout.md", "docs/policy.md",
    "docs/studio.md", "docs/transform.md", "examples/approval-table.json",
    "examples/choices.json", "examples/confirmation.json", "examples/csv/config.json",
    "examples/csv/payments.csv", "examples/csv/sales.csv", "examples/proposed-rule.json",
    "examples/proposed-table.json", "examples/recipe.json", "examples/settlement.json",
    "examples/sources.json", "examples/studio.json", "examples/suggestions.json",
    "examples/transform.json",
)


def include_notices(packages, directory):
    with (directory / "THIRD-PARTY-NOTICES.txt").open("w", encoding="utf-8") as out:
        for package in packages:
            if not package["source"]:
                continue
            print(package["name"], package["version"], package["license"], file=out)
            root = Path(package["manifest_path"]).parent
            documents = sorted(p for p in root.iterdir() if p.is_file() and
                               p.name.upper().startswith(("LICENSE", "COPYRIGHT", "COPYING", "NOTICE")))
            if not documents:
                raise RuntimeError(f"Check license files for {package['name']}")
            for document in documents:
                print(document.name, document.read_text(encoding="utf-8"), sep="\n", file=out)
            print("\n", file=out)


def main():
    if platform.system() != "Darwin":
        raise SystemExit("Run this packaging script on macOS.")
    os.chdir(Path(__file__).resolve().parents[1])
    z3 = shutil.which("z3")
    if not z3:
        raise SystemExit("Install Z3, then put z3 on PATH.")
    solver = Path(z3).resolve()
    notice = solver.parent.parent / "LICENSE.txt"
    if not notice.exists():
        raise SystemExit(f"Z3 license not found at {notice}. Use the Homebrew installation.")
    for library in subprocess.check_output(["otool", "-L", solver], text=True).splitlines()[1:]:
        if not library.strip().startswith(("/usr/lib/", "/System/Library/")):
            raise SystemExit(f"Z3 needs a separate library: {library.strip()}")
    arch = platform.machine()
    subprocess.run(["lipo", solver, "-verify_arch", arch], check=True)
    subprocess.run(["cargo", "build", "--locked", "--release", "--bin", "jade-facet"], check=True)
    host = subprocess.check_output(["rustc", "--print", "host-tuple"], text=True).strip()
    metadata = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--locked", "--offline", "--format-version", "1", "--filter-platform", host]))
    binary = Path(metadata["target_directory"]) / "release" / "jade-facet"
    subprocess.run(["lipo", binary, "-verify_arch", arch], check=True)
    output = Path("dist") / f"Facet-macOS-{arch}.zip"
    output.parent.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=output.parent) as temporary:
        app = Path(temporary) / "Facet"
        (app / "tools").mkdir(parents=True)
        (app / "examples" / "csv").mkdir(parents=True)
        (app / "docs").mkdir()
        shutil.copy2(binary, app / "jade-facet")
        shutil.copy2("Facet.command", app)
        shutil.copy2(solver, app / "tools" / "z3")
        shutil.copy2(notice, app / "tools" / "Z3-LICENSE.txt")
        include_notices(metadata["packages"], app)
        for source in BUNDLED_FILES:
            shutil.copyfile(source, app / source)
        (app / "はじめに.txt").write_text(
            "Jade Facet\n\n"
            "1. 書き込み可能な場所にフォルダごと展開します。\n"
            "2. Facet.command をダブルクリックし、開いたターミナルはそのままにします。\n"
            "3. ブラウザで B01 の候補を確定します。手順は左下の「使い方」と docs/studio.md にあります。\n"
            "4. ⌘K で B03 を検索して、入金に対応する売上を選びます。\n"
            "5. 終了するときはターミナルで Control+C を押します。\n\n"
            "台帳はこのフォルダの facet-data に平文で保存されます。\n"
            "フォルダを移動・削除する前に「台帳管理」からバックアップを保存してください。\n"
            "Facet.command は同梱の Z3 を使います。CLI では PATH に tools を追加してください。\n",
            encoding="utf-8")
        archive = Path(temporary) / output.name
        subprocess.run(["ditto", "-c", "-k", "--norsrc", "--keepParent", app, archive], check=True)
        archive.replace(output)
    print(output.resolve())


if __name__ == "__main__":
    main()
