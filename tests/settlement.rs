use jade_facet::Job;
use serde_json::json;
use std::process::Command;

#[test]
fn sample_reconciles_and_flags_short_payment() {
    let output = Command::new(env!("CARGO_BIN_EXE_jade-facet"))
        .args(["run", "examples/settlement.json"])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&output.stdout).unwrap(),
        json!([
            {"group":"G1","sales":["A01","A02"],"payment":"B01","due":100000,"paid":100000,"matched":true,"executive":false},
            {"group":"G2","sales":["A03"],"payment":"B02","due":1000000,"paid":999999,"matched":false,"executive":true}
        ])
    );
}

#[test]
fn report_renders_untrusted_ids_as_text() {
    let mut job: Job = serde_json::from_str(include_str!("../examples/settlement.json")).unwrap();
    job.sales[0].id = "<script>&".into();
    let report = facet_report::html(&job.run().unwrap());
    assert!(!report.contains("<script>"));
    assert!(report.contains("&lt;script&gt;&amp;"));
    assert!(report.contains("<td>一致</td><td>不要</td>"));
    assert!(report.contains("<td>要確認</td><td>必要</td>"));
}
