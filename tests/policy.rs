use jade_facet::book::Book;
use serde_json::Value;
use std::{fs, path::Path, process::Command};

const APPROVAL: &str = "examples/approval-table.json";
const PROPOSED: &str = "examples/proposed-table.json";

fn book(dir: &Path, action: &str) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_jade-facet"));
    command.args(["book", action]).arg(dir);
    command
}

fn read(command: &mut Command) -> Value {
    let result = command.output().unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    serde_json::from_slice(&result.stdout).unwrap()
}

fn reject(command: &mut Command, message: &str) {
    let result = command.output().unwrap();
    assert_eq!(result.status.code(), Some(1));
    assert!(result.stdout.is_empty());
    let error = String::from_utf8_lossy(&result.stderr);
    assert!(error.contains(message), "{error}");
}

#[test]
fn adoption_requires_z3_but_reading_and_restoring_a_verified_table_do_not() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let path = dir.join("book.json");
    read(book(dir, "init").arg("examples/confirmation.json"));
    let original = read(book(dir, "confirm").args(["0", "examples/choices.json"]));
    assert!(original.get("table").is_none());
    assert_eq!(original["confirmed"][0]["executive"], true);
    let before = fs::read(&path).unwrap();
    reject(
        book(dir, "set-table").args(["1", APPROVAL]).env("PATH", ""),
        "z3",
    );
    assert_eq!(fs::read(&path).unwrap(), before);

    let approved = read(book(dir, "set-table").args(["1", APPROVAL, "--actor", "田中"]));
    assert_eq!(approved["revision"], 2);
    assert_eq!(approved["confirmed"][0]["executive"], false);
    let before = fs::read(&path).unwrap();
    assert_eq!(read(book(dir, "show").env("PATH", "")), approved);
    assert_eq!(read(book(dir, "set-table").args(["2", APPROVAL])), approved);
    reject(book(dir, "set-table").args(["1", APPROVAL]), "revision");
    reject(
        book(dir, "diff-rule").arg("examples/proposed-rule.json"),
        "diff-table",
    );
    read(book(dir, "diff-rule").args(["examples/proposed-rule.json", "1"]));
    assert_eq!(fs::read(&path).unwrap(), before);

    let reduced = read(book(dir, "cancel").args(["2", "B01"]));
    assert_eq!(reduced["confirmed"][0]["executive"], false);
    let history = read(book(dir, "history").env("PATH", ""));
    assert_eq!(history["entries"][1]["action"], "policy");
    assert_eq!(history["entries"][1]["audit"]["actor"], "田中");
    assert_eq!(history["entries"][2]["table"], approved["table"]);
    read(book(dir, "restore").args(["3", "1"]).env("PATH", ""));
    let mut restored = read(book(dir, "restore").args(["4", "2"]).env("PATH", ""));
    assert_eq!(restored["revision"], 5);
    restored["revision"] = 2.into();
    assert_eq!(restored, approved);

    let saved: Book = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    assert_eq!(saved.job().rule.executive_at, 100_000);
    assert!(saved.table_at(1).unwrap().is_none());
    assert_eq!(saved.table_at(2).unwrap().unwrap().rows[0].id, "ordinary");
    assert_eq!(saved.table_at(5).unwrap(), saved.table_at(2).unwrap());
    assert!(saved.table_at(6).is_err());
}

#[test]
fn retained_copy_detects_rewritten_policy_even_after_another_table_replaces_it() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let path = dir.join("book.json");
    let baseline = dir.join("verified.json");
    read(book(dir, "init").arg("examples/confirmation.json"));
    read(book(dir, "set-table").args(["0", APPROVAL]));
    fs::copy(&path, &baseline).unwrap();
    read(book(dir, "set-table").args(["1", PROPOSED]));
    assert_eq!(
        read(book(dir, "check").arg(&baseline))["checked_through"],
        1
    );

    let mut data: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    data["history"][1]["previous_table"]["rows"][0]["id"] = "renamed".into();
    fs::write(path, data.to_string()).unwrap();
    assert_eq!(
        read(book(dir, "show").arg("1"))["table"]["rows"][0]["id"],
        "renamed"
    );
    reject(book(dir, "check").arg(&baseline), "table differs");
}

#[test]
fn invalid_saved_tables_cannot_be_hidden_by_a_restore() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let path = dir.join("book.json");
    read(book(dir, "init").arg("examples/confirmation.json"));
    read(book(dir, "set-table").args(["0", APPROVAL]));
    read(book(dir, "restore").args(["1", "0"]));
    let saved: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    for (field, value, message) in [
        (
            "/history/1/previous_table/rows/2/executive",
            false.into(),
            "invalid history",
        ),
        (
            "/history/1/previous_table/rows/0/from_yen",
            1.into(),
            "expected one rule",
        ),
        (
            "/history/0/operation/action",
            "confirm".into(),
            "invalid history",
        ),
    ] {
        let mut corrupted = saved.clone();
        *corrupted.pointer_mut(field).unwrap() = value;
        let bytes = serde_json::to_vec(&corrupted).unwrap();
        fs::write(&path, &bytes).unwrap();
        reject(book(dir, "show").env("PATH", ""), message);
        reject(book(dir, "restore").args(["2", "1"]), message);
        assert_eq!(fs::read(&path).unwrap(), bytes);
    }
}

#[test]
fn a_policy_must_cover_unseen_amounts_and_require_approval_at_one_million_yen() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let path = dir.join("book.json");
    let proposal = dir.join("proposal.json");
    read(book(dir, "init").arg("examples/confirmation.json"));
    let before = fs::read(&path).unwrap();
    let mut table: Value =
        serde_json::from_str(include_str!("../examples/approval-table.json")).unwrap();
    for (start, executive) in [(1_000_000, false), (1_000_001, true), (999_999, true)] {
        table["rows"][2]["from_yen"] = start.into();
        table["rows"][2]["executive"] = executive.into();
        fs::write(&proposal, table.to_string()).unwrap();
        reject(
            book(dir, "set-table").arg("0").arg(&proposal),
            "check-table",
        );
        assert_eq!(fs::read(&path).unwrap(), before);
    }
}
