use serde_json::{Value, json};
use std::{fs, process::Command};

fn cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_jade-facet"))
}

#[test]
fn decides_without_z3_but_never_claims_verification_without_it() {
    let table = "examples/approval-table.json";
    let run = |inputs: &[&str]| {
        let result = cli()
            .env("PATH", "")
            .args(["decide", table])
            .args(inputs)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        serde_json::from_slice::<Value>(&result.stdout).unwrap()
    };
    let rows = run(&["examples/settlement.json"]);
    assert_eq!(
        rows,
        run(&[
            "examples/csv/config.json",
            "examples/csv/sales.csv",
            "examples/csv/payments.csv"
        ])
    );
    assert_eq!(rows[0]["rule_id"], "ordinary");
    assert_eq!(rows[0]["executive"], false);
    assert_eq!(rows[1]["rule_id"], "large");
    assert_eq!(rows[1]["executive"], true);
    let check = cli()
        .env("PATH", "")
        .args(["check-table", table])
        .output()
        .unwrap();
    assert!(!check.status.success());
    assert!(check.stdout.is_empty());
}

#[test]
fn finds_policy_violation_in_complete_unambiguous_table() {
    let dir = tempfile::tempdir().unwrap();
    let table = dir.path().join("unsafe.json");
    let rows = json!({"rows":[
        {"id":"review","from_yen":0,"through_yen":u64::MAX,"matched":false,"executive":true},
        {"id":"skip","from_yen":0,"through_yen":u64::MAX,"matched":true,"executive":false}
    ]});
    fs::write(&table, rows.to_string()).unwrap();
    let check = cli().arg("check-table").arg(table).output().unwrap();
    assert!(!check.status.success());
    assert_eq!(
        serde_json::from_slice::<Value>(&check.stdout).unwrap(),
        json!({
            "issues":[], "violations":[{"row":"skip","yen":1000000,"matched":true}]
        })
    );
}

#[test]
fn invalid_table_rejects_the_entire_job() {
    let dir = tempfile::tempdir().unwrap();
    let table = dir.path().join("bad.json");
    for content in [
        r#"{"rows":[]}"#,
        r#"{"rows":[{"id":"x","from_yen":0,"through_yen":18446744073709551615,"executive":true,"match":true}]}"#,
        r#"{"rows":[{"id":"x","from_yen":0,"through_yen":1000000,"executive":true}]}"#,
    ] {
        fs::write(&table, content).unwrap();
        let result = cli()
            .arg("decide")
            .arg(&table)
            .arg("examples/settlement.json")
            .output()
            .unwrap();
        assert!(!result.status.success());
        assert!(result.stdout.is_empty());
    }
}

#[test]
fn compares_csv_and_json_and_rejects_invalid_tables_on_either_side() {
    let old = "examples/approval-table.json";
    let new = "examples/proposed-table.json";
    let run = |args: &[&str]| {
        let output = cli().arg("diff-table").args(args).output().unwrap();
        assert!(output.status.success());
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    let report = run(&[old, new, "examples/settlement.json"]);
    assert_eq!(
        report,
        run(&[
            old,
            new,
            "examples/csv/config.json",
            "examples/csv/sales.csv",
            "examples/csv/payments.csv"
        ])
    );
    assert_eq!(report["affected"][0]["payment"], "B01");
    let dir = tempfile::tempdir().unwrap();
    let bad = dir.path().join("gap.json");
    fs::write(&bad, r#"{"rows":[]}"#).unwrap();
    for pair in [[old, bad.to_str().unwrap()], [bad.to_str().unwrap(), new]] {
        let output = cli()
            .arg("diff-table")
            .args(pair)
            .arg("examples/settlement.json")
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1));
        assert!(output.stdout.is_empty());
    }
}

#[test]
fn book_tables_use_only_confirmations_at_the_requested_revision_without_writes() {
    let dir = tempfile::tempdir().unwrap();
    let book = |action: &str, args: &[&str]| {
        cli()
            .args(["book", action])
            .arg(dir.path())
            .args(args)
            .output()
            .unwrap()
    };
    let read = |action: &str, args: &[&str]| {
        let output = book(action, args);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    read("init", &["examples/confirmation.json"]);
    read("confirm", &["0", "examples/choices.json"]);
    read("cancel", &["1", "B01"]);
    let path = dir.path().join("book.json");
    let original = fs::read(&path).unwrap();
    let old = "examples/approval-table.json";
    let new = "examples/proposed-table.json";
    let past = read("decide", &[old, "1"]);
    assert_eq!(past["revision"], 1);
    assert_eq!(past["confirmed"].as_array().unwrap().len(), 2);
    assert_eq!(past["confirmed"][0]["rule_id"], "ordinary");
    assert_eq!(past["confirmed"][0]["executive"], false);
    let latest = read("decide", &[new]);
    assert_eq!(latest["revision"], 2);
    assert_eq!(latest["confirmed"].as_array().unwrap().len(), 1);
    assert_eq!(latest["confirmed"][0]["payment"], "B02");
    assert_eq!(latest["confirmed"][0]["executive"], true);
    assert_eq!(
        read("diff-table", &[old, new]),
        read("diff-table", &[old, new, "2"])
    );
    for output in [
        book("diff-table", &[old, new, "3"]),
        book("decide", &[old, "3"]),
    ] {
        assert_eq!(output.status.code(), Some(1));
        assert!(output.stdout.is_empty());
    }
    assert_eq!(fs::read(path).unwrap(), original);
}
