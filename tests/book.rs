use serde_json::{Value, json};
use std::{
    fs,
    path::Path,
    process::{Command, Stdio},
};

fn book(dir: &Path, action: &str) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_jade-facet"));
    command.args(["book", action]).arg(dir);
    command
}

#[test]
fn concurrent_writers_cannot_both_commit_the_same_revision() {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    let init = book(dir, "init")
        .arg("examples/confirmation.json")
        .output()
        .unwrap();
    assert!(init.status.success());
    let mut writers = Vec::new();
    for (id, sales) in [("B01", vec!["A01", "A02"]), ("B02", vec!["A03"])] {
        let path = dir.join(format!("{id}.json"));
        fs::write(&path, json!([{"payment":id,"sales":sales}]).to_string()).unwrap();
        writers.push(
            book(dir, "confirm")
                .arg("0")
                .arg(path)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap(),
        );
    }
    let mut results = writers
        .into_iter()
        .map(|p| p.wait_with_output().unwrap())
        .collect::<Vec<_>>();
    results.sort_by_key(|r| !r.status.success());
    assert!(results[0].status.success());
    assert!(!results[1].status.success());
    assert!(results[1].stdout.is_empty());
    assert!(String::from_utf8_lossy(&results[1].stderr).contains("revision"));
    let shown = book(dir, "show").output().unwrap();
    assert_eq!(shown.stdout, results[0].stdout);
    let state: Value = serde_json::from_slice(&shown.stdout).unwrap();
    assert_eq!(state["revision"], 1);
    assert_eq!(state["confirmed"].as_array().unwrap().len(), 1);
}

#[test]
fn invalid_batch_and_reinitialization_leave_the_saved_csv_job_intact() {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    let init = book(dir, "init")
        .args([
            "examples/csv/config.json",
            "examples/csv/sales.csv",
            "examples/csv/payments.csv",
        ])
        .output()
        .unwrap();
    assert!(init.status.success());
    let path = dir.join("book.json");
    let original = fs::read(&path).unwrap();
    for result in [
        book(dir, "confirm")
            .args(["0", "examples/choices.json"])
            .output()
            .unwrap(),
        book(dir, "init")
            .arg("examples/confirmation.json")
            .output()
            .unwrap(),
    ] {
        assert!(!result.status.success());
        assert!(result.stdout.is_empty());
        assert_eq!(fs::read(&path).unwrap(), original);
    }
    assert_eq!(book(dir, "show").output().unwrap().stdout, init.stdout);
}

#[test]
fn restore_preserves_history_and_never_reuses_a_revision() {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    let run = |action, args: &[&str]| {
        let result = book(dir, action).args(args).output().unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        serde_json::from_slice::<Value>(&result.stdout).unwrap()
    };
    run("init", &["examples/confirmation.json"]);
    let first = run("confirm", &["0", "examples/choices.json"]);
    let second = run("cancel", &["1", "B01"]);
    let mut restored = run("restore", &["2", "1"]);
    assert_eq!(restored["revision"], 3);
    restored["revision"] = json!(1);
    assert_eq!(restored, first);
    assert_eq!(run("show", &["2"]), second);
    let mut log = run("history", &[]);
    for entry in log["entries"].as_array_mut().unwrap() {
        let audit = entry.as_object_mut().unwrap().remove("audit").unwrap();
        assert_eq!(audit["actor"], Value::Null);
        assert!(audit["recorded_at_ms"].as_u64().unwrap() > 0);
    }
    assert_eq!(log["base_revision"], 0);
    assert_eq!(
        log["entries"][2],
        json!({
            "revision":3, "action":"restore","source_revision":1,
            "choices":serde_json::from_str::<Value>(include_str!("../examples/choices.json")).unwrap()
        })
    );
    let path = dir.join("book.json");
    let before = fs::read(&path).unwrap();
    assert_eq!(run("restore", &["3", "1"])["revision"], 3);
    for args in [["2", "0"], ["3", "4"]] {
        let failed = book(dir, "restore").args(args).output().unwrap();
        assert!(!failed.status.success());
        assert!(failed.stdout.is_empty());
    }
    assert_eq!(fs::read(path).unwrap(), before);
}

#[test]
fn check_accepts_new_revisions_but_rejects_a_rewritten_actor() {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    let path = dir.join("book.json");
    let reviewed = dir.join("reviewed.json");
    assert!(
        book(dir, "init")
            .arg("examples/confirmation.json")
            .output()
            .unwrap()
            .status
            .success()
    );
    let confirm = book(dir, "confirm")
        .args(["0", "examples/choices.json", "--actor", "田中"])
        .output()
        .unwrap();
    assert!(confirm.status.success());
    fs::copy(&path, &reviewed).unwrap();
    let cancel = book(dir, "cancel")
        .args(["1", "B01", "--actor", "Lee"])
        .output()
        .unwrap();
    assert!(cancel.status.success());
    let check = || book(dir, "check").arg(&reviewed).output().unwrap();
    let result = check();
    assert!(result.status.success());
    assert_eq!(
        serde_json::from_slice::<Value>(&result.stdout).unwrap(),
        json!({"checked_through":1})
    );
    let mut saved: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(saved["history"][0]["audit"]["actor"], "田中");
    saved["history"][0]["audit"]["actor"] = "Lee".into();
    fs::write(path, saved.to_string()).unwrap();
    let failed = check();
    assert!(!failed.status.success());
    assert!(failed.stdout.is_empty());
}
