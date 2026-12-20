"""Submit competing choices to one live book and inspect responses, history and disk."""
import json
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from threading import Barrier
from urllib.error import HTTPError

from studio_driver import api, server


OPTIONS = {"One": ["A04"], "Two": ["A05", "A06"]}


def send(url, book, revision, actor, start=None):
    change = {"action": "cancel", "payment": "B03"} if actor == "Cancel" else {
        "action": "confirm", "choices": [{"payment": "B03", "sales": OPTIONS[actor]}],
    }
    if start:
        start.wait(timeout=10)
    try:
        updated = api(url, "update", id=book, actor=actor, revision=revision, change=change)
        return 200, actor, updated["revision"]
    except HTTPError as error:
        if error.code not in (409, 422):
            raise
        return error.code, actor, None


def run(commands, directory):
    results = []
    owner = None
    with server(directory) as url, ThreadPoolExecutor(max_workers=2) as pool:
        book, = api(url, "home")["books"]
        book = book["id"]
        path = Path(directory) / book / "book.json"
        for command in commands:
            op = command["op"]
            rev = command["revision"]
            before = path.read_bytes()
            if op == "init":
                replies = []
            elif op == "race":
                barrier = Barrier(2)
                requests = [pool.submit(send, url, book, rev, actor, barrier) for actor in OPTIONS]
                replies = [future.result() for future in requests]
            elif op in ("cancel", "retry", "stale"):
                actor = "Cancel" if op == "cancel" or (op == "stale" and owner) else owner or "One"
                replies = [send(url, book, rev, actor)]
            else:
                raise ValueError(op)

            accepted = [(actor, value) for status, actor, value in replies if status == 200]
            if accepted:
                winner, _ = accepted[0]
                owner = None if winner == "Cancel" else winner
            actual = api(url, "load", id=book)
            confirmed = actual["confirmed"]
            remaining = actual["view"]["remaining"]
            entries = actual["history"]["entries"]
            revision = actual["view"]["revision"]
            after = path.read_bytes()
            consistent = all(value == revision for _, value in accepted)
            if not accepted or revision == rev:
                consistent &= before == after
            if owner:
                consistent &= bool(confirmed and entries and
                                   entries[-1]["audit"]["actor"] == owner and
                                   confirmed[0]["payments"] == ["B03"] and
                                   confirmed[0]["sales"] == OPTIONS[owner])
            else:
                consistent &= not confirmed
            results.append({
                "revision": revision, "entries": len(entries), "confirmed": len(confirmed),
                "candidates": sum(len(p["candidates"]) for p in remaining if p["payment"] == "B03"),
                "accepted": len(accepted), "stale": sum(status == 409 for status, _, _ in replies),
                "refused": sum(status == 422 for status, _, _ in replies), "consistent": consistent,
            })
    return results


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as directory:
        json.dump(run(json.load(sys.stdin), directory), sys.stdout)
