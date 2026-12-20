"""Exercise the real HTTP server, disk persistence and downloaded report per trace."""
import csv
import io
import json
import sqlite3
import subprocess
import sys
import tempfile
from contextlib import closing, contextmanager
from pathlib import Path
from urllib.error import HTTPError
from urllib.request import Request, urlopen


@contextmanager
def server(directory):
    with subprocess.Popen([sys.argv[1], "studio", directory, "--port", "0"],
                          stdout=subprocess.PIPE, text=True) as child:
        try:
            url = child.stdout.readline().strip()
            if not url.startswith("http://127.0.0.1:"):
                raise RuntimeError(f"failed to start studio: {url}")
            yield url.rstrip("/")
        finally:
            child.terminate()
            child.wait(timeout=10)


def request(url, path, body, content_type="application/json"):
    headers = {"Content-Type": content_type, "Origin": url, "X-Facet": "studio"}
    with urlopen(Request(url + path, data=body, headers=headers), timeout=20) as response:
        return response.read()


def api(url, op, **params):
    raw = request(url, "/api", json.dumps({"op": op, **params}).encode())
    return raw if op in {"export", "input_workbook"} else json.loads(raw)


def create(url):
    def source(lines):
        sheets = json.loads(request(url, "/import/csv", lines.encode(), "text/csv"))
        if len(sheets) != 1:
            raise ValueError("expected one CSV table")
        return {field: sheets[0][field] for field in ("columns", "rows")}

    def mapping(name, steps):
        return {"plan": {"source": name, "steps": steps}, "id": "id", "group": "group", "yen": "yen"}

    sales = source("id,group,yen\nA01, G1,60000\nA02,G1,40000\nA03,G1,1\n")
    payments = source("id,group,yen\nB01,G1,100000\n")
    steps = [{"op": "trim", "column": "group"},
             {"op": "filter", "column": "yen", "comparison": "ge", "value": "2"}]
    recipe = {"sources": {"s": sales, "p": payments}, "sales": mapping("s", steps),
              "payments": mapping("p", []), "query": {"min_yen": 0},
              "rule": {"executive_at": 100000}}
    return api(url, "create", name="照合テスト", recipe=recipe)["id"]


def database(path, yen, paid):
    with closing(sqlite3.connect(path)) as connection, connection:
        connection.execute('CREATE TABLE sales (id TEXT, "group" TEXT, yen TEXT)')
        connection.execute('CREATE TABLE payments (id TEXT, "group" TEXT, yen TEXT)')
        connection.execute('INSERT INTO sales VALUES (?, ?, ?)', ("001", "小川商会", yen))
        connection.execute('INSERT INTO payments VALUES (?, ?, ?)', ("007", "小川商会", paid))


def interchange(commands, directory):
    observations = []
    with server(directory) as url:
        for i, command in enumerate(commands):
            db = Path(directory) / f"source{i}.sqlite"
            database(db, command["yen"], command["paid"])
            sources = json.loads(request(url, "/import/sqlite", db.read_bytes(), "application/octet-stream"))
            plan = api(url, "home")["sample"]
            plan["query"]["min_yen"] = command["minimum"]
            for sheet in sources:
                name = {"sales": "売上", "payments": "入金"}[sheet.pop("name")]
                plan["sources"][name] = sheet
            book = api(url, "create", name="往復", recipe=plan)["id"]
            xlsx = api(url, "input_workbook", id=book)
            outputs = json.loads(request(url, "/import/xlsx", xlsx, "application/octet-stream"))
            plan["sources"] = {sheet.pop("name"): sheet for sheet in outputs}
            preview = api(url, "preview", recipe=plan)
            observations.append({
                "sales": plan["sources"]["売上"]["rows"],
                "payments": plan["sources"]["入金"]["rows"],
                "matched": preview["groups"][0]["matched"],
                "candidates": preview["remaining"][0]["candidates"],
            })
    return observations


def recipe(commands, directory):
    observations = []
    with server(directory) as url:
        sample = api(url, "example_recipe")
        if sample != json.loads(Path("examples/recipe.json").read_text()):
            raise ValueError("embedded recipe differs from examples/recipe.json")
        saved = api(url, "home")["books"]
        for command in commands:
            sample["sources"]["売上一覧"]["rows"][0][2] = command["amount"]
            sample["sources"]["追加分"]["rows"][0][2] = command["extra"]
            try:
                output = api(url, "preview", recipe=sample)
            except HTTPError as error:
                if error.code != 422:
                    raise
                observations.append({"ok": False, "due": 0, "matches": [], "approvals": []})
                continue
            rows = output["job"]["sales"]
            payment = next(p for p in output["remaining"] if p["payment"] == "B01")
            observations.append({
                "ok": True, "due": next(row["yen"] for row in rows if row["id"] == "01"),
                "matches": [sale for ids in payment["candidates"] for sale in ids],
                "approvals": sorted(sale for row in output["groups"] if row["executive"]
                                    for sale in row["sales"]),
            })
        if api(url, "home")["books"] != saved:
            raise ValueError("preview created a book")
    return observations


def run(commands, directory):
    results = []
    book = None
    while commands:
        with server(directory) as url:
            while commands:
                command = commands.pop(0)
                op = command["op"]
                rev = command["revision"]
                accepted = True
                if op == "import":
                    book = create(url)
                elif op == "recover":
                    copy = api(url, "backup", id=book)
                    saved = api(url, "recover", name="コピー", book=copy)["id"]
                    if saved == book or api(url, "check", id=saved, book=copy)["checked_through"] != rev:
                        raise ValueError("recovery did not create a separate verified book")
                    book = saved
                elif op == "report":
                    raw = api(url, op="export", id=book, revision=rev, scope="confirmed", format="csv")
                    rows = list(csv.DictReader(io.StringIO(raw.decode("utf-8-sig"))))
                    if len(rows) != 1 or rows[0]["入金ID"] != "B01":
                        raise ValueError("missing confirmed payment in report")
                elif op != "restart":
                    match op:
                        case "confirm":
                            change = {"action": op, "choices": [{"payment": "B01", "sales": ["A01", "A02"]}]}
                        case "policy":
                            change = {"action": op, "table": json.loads(Path("examples/approval-table.json").read_text())}
                        case "cancel":
                            change = {"action": op, "payment": "B01"}
                        case "restore":
                            change = {"action": op, "target": 1}
                        case _:
                            raise ValueError(op)
                    try:
                        api(url, "update", id=book, revision=rev, actor="Test", change=change)
                    except HTTPError as error:
                        if error.code not in (409, 422):
                            raise
                        accepted = False
                data = api(url, "load", id=book)
                view = data["view"]
                group, = data["groups"]
                decisions = [row["executive"] for row in view["confirmed"]]
                if op == "report":
                    decisions = [{"必要": True, "不要": False}[row["役員承認"]] for row in rows]
                results.append({
                    "accepted": accepted, "revision": view["revision"],
                    "entries": len(data["history"]["entries"]),
                    "due": group["due"], "paid": group["paid"], "rule": group["rule_id"],
                    "confirmed": [row["payment"] for row in view["confirmed"]],
                    "approval": decisions,
                    "available": [row["payment"] for row in view["remaining"] if row["candidates"]],
                })
                if commands and commands[0]["op"] == "restart":
                    break
    return results


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as work:
        driver = {"recipe": recipe, "interchange": interchange, "studio": run}[sys.argv[2]]
        json.dump(driver(json.load(sys.stdin), work), sys.stdout)
