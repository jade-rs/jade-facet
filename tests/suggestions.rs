use serde_json::{Value, json};
use std::process::Command;

#[test]
fn suggests_independently_without_changing_settlement_rules() {
    let run = |mode| {
        Command::new(env!("CARGO_BIN_EXE_jade-facet"))
            .args([mode, "examples/suggestions.json"])
            .output()
            .unwrap()
    };
    let output = run("suggest");
    assert!(output.status.success());
    assert_eq!(
        serde_json::from_slice::<Value>(&output.stdout).unwrap(),
        json!([
            {"group":"G1","payment":"B01","paid":100000,"candidates":[["A03"],["A01","A02"]]},
            {"group":"G1","payment":"B02","paid":200000,"candidates":[["A01","A02","A03"]]},
            {"group":"G1","payment":"B03","paid":99999,"candidates":[]}
        ])
    );
    let settlement = run("run");
    assert!(!settlement.status.success());
    assert!(settlement.stdout.is_empty());
}
