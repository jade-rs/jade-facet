use facet_rules::table::Table;
use jade_facet::Job;

#[test]
fn group_balance_does_not_consume_any_sale() {
    let job: Job = serde_json::from_str(include_str!("../examples/confirmation.json")).unwrap();
    let groups = job.balances(None).unwrap();
    assert_eq!(groups[0].payments, ["B01", "B02", "B03", "B04"]);
    assert_eq!(groups[0].sales, ["A01", "A02", "A03"]);
    assert_eq!((groups[0].due, groups[0].paid), (200_000, 400_000));
    assert!(!groups[0].matched);
    assert_eq!(job.confirm(&[]).unwrap().remaining[0].candidates.len(), 2);
}

#[test]
fn statement_uses_the_selected_policy_and_escapes_labels() {
    let mut job: Job = serde_json::from_str(include_str!("../examples/settlement.json")).unwrap();
    job.payments[0].yen -= 1;
    job.sales[0].id = "<img>".into();
    let table: Table =
        serde_json::from_str(include_str!("../examples/approval-table.json")).unwrap();
    let groups = job.balances(Some(&table)).unwrap();
    assert_eq!(groups[0].rule_id, "discrepancy");
    assert!(groups[0].executive);
    let html = facet_report::statement("<script>", "版 0 & 1", &groups);
    assert!(html.contains("&lt;script&gt;"));
    assert!(html.contains("&lt;img&gt;"));
    assert!(html.contains("版 0 &amp; 1"));
    assert!(!html.contains("<script>"));
    assert!(html.contains("<td>-2</td>"));
}
