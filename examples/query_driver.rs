use facet_query::pipeline::{Grid, Plan};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

#[derive(Deserialize)]
struct Command {
    input: Grid,
    other: Grid,
    steps: Vec<Variant>,
}

#[derive(Deserialize)]
struct Variant {
    tag: String,
    value: Map<String, Value>,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let commands: Vec<Command> = serde_json::from_reader(std::io::stdin())?;
    let mut observations = Vec::new();
    for command in commands {
        let sources = BTreeMap::from([
            ("input".into(), command.input),
            ("other".into(), command.other),
        ]);
        let mut steps = Vec::new();
        for Variant { tag, mut value } in command.steps {
            value.insert("op".into(), Value::String(tag.to_ascii_lowercase()));
            steps.push(serde_json::from_value(Value::Object(value))?);
        }
        let plan = Plan {
            source: "input".into(),
            steps,
        };
        observations.push(match plan.execute(&sources) {
            Ok(grid) => json!({"ok": true, "grid": grid}),
            Err(_) => json!({"ok": false, "grid": {"columns": [], "rows": []}}),
        });
    }
    serde_json::to_writer(std::io::stdout(), &observations)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn published_plan_round_trips_and_preserves_unmatched_sales() {
        let sources = serde_json::from_str(include_str!("sources.json")).unwrap();
        let input: Value = serde_json::from_str(include_str!("transform.json")).unwrap();
        let plan: Plan = serde_json::from_value(input.clone()).unwrap();
        assert_eq!(serde_json::to_value(&plan).unwrap(), input);
        let grid = plan.execute(&sources).unwrap();
        assert_eq!(grid.columns, ["shop", "yen", "city"]);
        assert_eq!(
            grid.rows,
            [
                ["01", "60000", "東京"],
                ["02", "56000", "大阪"],
                ["03", "3500", ""]
            ]
        );
    }

    #[test]
    fn rejects_unknown_fields_operations_and_comparisons() {
        for step in [
            json!({"op":"trim","column":"id","other":false}),
            json!({"op":"filter","column":"id","comparison":"like","value":"text"}),
            json!({"op":"sort","column":"id","descending":"true"}),
            json!({"op":"remove","column":"id"}),
        ] {
            assert!(serde_json::from_value::<Plan>(json!({"source":"s","steps":[step]})).is_err());
        }
        assert!(
            serde_json::from_value::<Plan>(json!({"source":"s","steps":[],"typo":true})).is_err()
        );
        assert!(
            serde_json::from_value::<Grid>(json!({"columns":["a"],"rows":[],"typo":true})).is_err()
        );
    }
}
