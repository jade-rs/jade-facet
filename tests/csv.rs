use std::{
    fs,
    process::{Command, Output},
};

fn run(paths: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_jade-facet"))
        .arg("run")
        .args(paths)
        .output()
        .unwrap()
}

#[test]
fn csv_and_json_produce_the_same_settlements() {
    let json = run(&["examples/settlement.json"]);
    let csv = run(&[
        "examples/csv/config.json",
        "examples/csv/sales.csv",
        "examples/csv/payments.csv",
    ]);
    assert!(json.status.success());
    assert!(
        csv.status.success(),
        "{}",
        String::from_utf8_lossy(&csv.stderr)
    );
    assert_eq!(csv.stdout, json.stdout);
}

#[test]
fn validates_csv_even_without_data_rows() {
    let path = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("facet-sales-{}.csv", std::process::id()));
    let file = path.to_str().unwrap();
    let paths = [
        "examples/csv/config.json",
        file,
        "examples/csv/payments.csv",
    ];
    for bad in [
        "",
        "id,id,yen\n",
        "id,group,yen,extra\n",
        "id,group,yen\nA,G,-1\n",
    ] {
        fs::write(file, bad).unwrap();
        let output = run(&paths);
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8_lossy(&output.stderr).contains(file));
    }
    fs::write(file, "yen,id,group\n").unwrap();
    assert!(run(&paths).status.success());
    fs::write(file, "yen,id,group\n100000,\"A,01\",G1\n").unwrap();
    let output = run(&paths);
    fs::remove_file(file).unwrap();
    assert!(output.status.success());
    let rows: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(rows[0]["sales"][0], "A,01");
    assert_eq!(rows[0]["matched"], true);
}
