use serde_json::{Value, json};
use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

fn confirm(path: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_jade-facet"))
        .arg("confirm")
        .arg(path)
        .arg("examples/confirmation.json")
        .output()
        .unwrap()
}

#[test]
fn repeated_choices_produce_one_row_per_payment() {
    let sample = confirm(Path::new("examples/choices.json"));
    assert!(sample.status.success());
    let snapshot: Value = serde_json::from_slice(&sample.stdout).unwrap();
    assert_eq!(snapshot["confirmed"].as_array().unwrap().len(), 2);
    assert_eq!(snapshot["confirmed"][0]["sales"], json!(["A01", "A02"]));
    assert_eq!(snapshot["confirmed"][0]["executive"], true);
    assert_eq!(
        snapshot["remaining"],
        json!([
            {"payment":"B03","group":"G1","paid":140000,"candidates":[]},
            {"payment":"B04","group":"G1","paid":60000,"candidates":[]}
        ])
    );

    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("retries.json");
    fs::write(
        &path,
        r#"[
        {"payment":"B02","sales":["A03"]},
        {"payment":"B01","sales":["A02","A01"]},
        {"payment":"B01","sales":["A01","A02"]}
    ]"#,
    )
    .unwrap();
    let retry = confirm(&path);
    assert!(retry.status.success());
    assert_eq!(retry.stdout, sample.stdout);
}

#[test]
fn conflict_fails_the_batch_without_printing_partial_results() {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("conflict.json");
    fs::write(
        &path,
        r#"[
        {"payment":"B01","sales":["A01","A02"]},
        {"payment":"B03","sales":["A02","A03"]}
    ]"#,
    )
    .unwrap();
    let conflict = confirm(&path);
    assert!(!conflict.status.success());
    assert!(conflict.stdout.is_empty());
    let error = String::from_utf8_lossy(&conflict.stderr);
    assert!(error.contains("B03") && error.contains("A02"));
}
