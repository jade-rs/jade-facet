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
