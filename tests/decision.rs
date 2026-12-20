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
