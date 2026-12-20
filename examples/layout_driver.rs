use facet_report::{Layout, Line};
use serde_json::{Value, json};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let line = |group: &str, paid, executive| Line {
        group: group.into(),
        sales: vec!["S1".into(), "S2".into()],
        payments: vec!["P1".into()],
        due: 100,
        paid,
        matched: paid == 100,
        executive,
        rule_id: if executive { "review" } else { "pass" }.into(),
    };
    let rows = [
        line("X", 110, false),
        line("Y", 100, true),
        line("Z", 80, true),
    ];
    let commands: Vec<Value> = serde_json::from_reader(std::io::stdin())?;
    let mut observations = Vec::new();
    for command in commands {
        let report = serde_json::from_value::<Layout>(command)
            .map_err(|err| err.to_string())
            .and_then(|layout| layout.render(&rows));
        observations.push(match report {
            Ok(output) => json!(output),
            Err(_) => json!({"title":"","columns":[],"rows":[],"totals":[],"note":""}),
        });
    }
    serde_json::to_writer(std::io::stdout(), &observations)?;
    Ok(())
}

#[test]
fn omitted_options_use_all_rows_and_no_note() {
    let input = json!({"title":"入金差額の確認表","columns":["group","difference","payments"]});
    let layout: Layout = serde_json::from_value(input.clone()).unwrap();
    let mut expected = input.clone();
    expected["filter"] = json!("all");
    expected["note"] = json!("");
    assert_eq!(serde_json::to_value(layout).unwrap(), expected);

    let mut typo = input;
    typo["filters"] = json!("unmatched");
    assert!(serde_json::from_value::<Layout>(typo).is_err());
}
