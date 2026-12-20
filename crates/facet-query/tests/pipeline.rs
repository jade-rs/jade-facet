use facet_query::pipeline::{Comparison, Grid, MAX_BYTES, MAX_COLUMNS, MAX_STEPS, Plan, Step};
use std::collections::BTreeMap;

fn grid<const N: usize>(columns: [&str; N], rows: &[[&str; N]]) -> Grid {
    Grid {
        columns: columns.map(String::from).into(),
        rows: rows.iter().map(|r| r.map(String::from).into()).collect(),
    }
}

fn run(input: Grid, steps: Vec<Step>) -> Result<Grid, String> {
    Plan {
        source: "data".into(),
        steps,
    }
    .execute(&BTreeMap::from([("data".into(), input)]))
}

fn filter(comparison: Comparison, value: &str) -> Step {
    Step::Filter {
        column: "a".into(),
        comparison,
        value: value.into(),
    }
}

#[test]
fn preserves_exact_text_and_tie_order_when_sorting() {
    let data = grid(
        ["a", "b"],
        &[["2", "x"], ["10", "s"], ["2", "y"], ["02", "z"]],
    );
    for (descending, expected) in [
        (false, [["02", "z"], ["10", "s"], ["2", "x"], ["2", "y"]]),
        (true, [["2", "x"], ["2", "y"], ["10", "s"], ["02", "z"]]),
    ] {
        let step = Step::Sort {
            column: "a".into(),
            descending,
        };
        assert_eq!(
            run(data.clone(), vec![step]).unwrap(),
            grid(["a", "b"], &expected)
        );
    }
}

#[test]
fn distinguishes_text_filters_from_integer_comparisons() {
    let data = grid(["a"], &[["02"], ["2"], ["10"], ["-3"]]);
    for (comparison, value, expected) in [
        (Comparison::Eq, "2", vec![["2"]]),
        (Comparison::Ne, "2", vec![["02"], ["10"], ["-3"]]),
        (Comparison::Contains, "0", vec![["02"], ["10"]]),
        (Comparison::Ge, "+2", vec![["02"], ["2"], ["10"]]),
        (Comparison::Le, "2", vec![["02"], ["2"], ["-3"]]),
    ] {
        let actual = run(data.clone(), vec![filter(comparison, value)]).unwrap();
        assert_eq!(actual, grid(["a"], &expected));
    }
    assert!(run(grid(["a"], &[]), vec![filter(Comparison::Ge, "")]).is_err());
    assert!(
        run(
            grid(["a"], &[["9"], [" 3"]]),
            vec![filter(Comparison::Le, "1")]
        )
        .is_err()
    );
}

#[test]
fn checks_all_rows_before_filter_and_each_referenced_source() {
    let mut invalid = grid(["a"], &[["keep"]]);
    invalid.rows.push(vec![]);
    assert!(run(invalid.clone(), vec![filter(Comparison::Eq, "keep")]).is_err());
    let input = grid(["a"], &[["keep"]]);
    let sources = BTreeMap::from([("s".into(), input.clone()), ("other".into(), invalid)]);
    let mut plan = Plan {
        source: "s".into(),
        steps: vec![filter(Comparison::Eq, "keep")],
    };
    assert_eq!(plan.execute(&sources).unwrap(), input);
    plan.steps.push(Step::Append {
        source: "other".into(),
    });
    assert!(plan.execute(&sources).unwrap_err().contains("step 2"));
    assert_eq!(sources["s"], input);
    plan.source = "absent".into();
    plan.steps.clear();
    assert!(plan.execute(&sources).is_err());
}

#[test]
fn rejects_blank_duplicate_and_unknown_columns() {
    for input in [grid(["a", "a"], &[]), grid(["a", " "], &[])] {
        assert!(run(input, vec![]).is_err());
    }
    let data = grid(["a", "b"], &[]);
    for step in [
        Step::Select { columns: vec![] },
        Step::Select {
            columns: vec!["a".into(), "a".into()],
        },
        Step::Rename {
            column: "b".into(),
            name: "a".into(),
        },
        Step::Trim { column: "c".into() },
        Step::Add {
            name: "a".into(),
            value: "".into(),
        },
        Step::Join {
            source: "data".into(),
            left: "a".into(),
            right: "a".into(),
        },
        Step::Unpivot {
            key: "a".into(),
            attribute: "x".into(),
            value: "x".into(),
        },
    ] {
        assert!(run(data.clone(), vec![step]).is_err());
    }
}

#[test]
fn sums_signed_amounts_and_rejects_intermediate_overflow() {
    let group = Step::Group {
        key: "id".into(),
        value: "yen".into(),
    };
    let amounts = grid(["id", "yen"], &[["02", "010"], ["2", "7"], ["02", "-12"]]);
    assert_eq!(
        run(amounts, vec![group.clone()]).unwrap(),
        grid(["id", "yen"], &[["02", "-2"], ["2", "7"]])
    );
    for values in [
        ["9223372036854775807", "1", "-1"],
        ["-9223372036854775808", "-1", "1"],
        ["0", "", "0"],
    ] {
        let input = grid(["id", "yen"], &values.map(|v| ["a", v]));
        assert!(run(input, vec![group.clone()]).is_err());
    }
}

fn pivot() -> Step {
    Step::Pivot {
        key: "id".into(),
        attribute: "name".into(),
        value: "v".into(),
    }
}

#[test]
fn pivot_distinguishes_an_empty_cell_from_an_unused_slot() {
    let columns = ["id", "name", "v"];
    for rows in [
        [["1", "a", ""], ["1", "a", "b"]],
        [["1", "id", "4"], ["2", "a", "5"]],
        [["1", " ", "4"], ["2", "a", "5"]],
    ] {
        assert!(run(grid(columns, &rows), vec![pivot()]).is_err());
    }
    let sparse = grid(columns, &[["1", "b", "3"], ["2", "a", "4"]]);
    let unpivot = Step::Unpivot {
        key: "id".into(),
        attribute: "name".into(),
        value: "v".into(),
    };
    assert_eq!(
        run(sparse, vec![pivot(), unpivot]).unwrap(),
        grid(
            columns,
            &[
                ["1", "b", "3"],
                ["1", "a", ""],
                ["2", "b", ""],
                ["2", "a", "4"]
            ]
        )
    );
}

#[test]
fn bounds_cartesian_joins_sparse_pivots_and_repeated_text() {
    let join = Step::Join {
        source: "data".into(),
        left: "a".into(),
        right: "a".into(),
    };
    assert!(run(grid(["a"], &[["x"]; 317]), vec![join]).is_err());

    let mut input = grid(["id", "name", "v"], &[]);
    input.rows = (0..2000)
        .map(|n| vec![n.to_string(), (n % 500).to_string(), "x".into()])
        .collect();
    assert!(run(input, vec![pivot()]).is_err());

    let add = Step::Add {
        name: "b".into(),
        value: "x".repeat(MAX_BYTES / 1000),
    };
    assert!(run(grid(["a"], &[["a"]; 1001]), vec![add]).is_err());
    let trim = Step::Trim { column: "a".into() };
    assert!(run(grid(["a"], &[]), vec![trim; MAX_STEPS + 1]).is_err());
    let columns = (0..=MAX_COLUMNS).map(|n| n.to_string()).collect();
    assert!(
        run(
            Grid {
                columns,
                rows: vec![]
            },
            vec![]
        )
        .is_err()
    );
}

#[test]
fn converts_only_well_formed_yen_and_preserves_identifiers() {
    use facet_query::pipeline::{Grid, Plan, Step};
    let plan = Plan {
        source: "s".into(),
        steps: vec![Step::NormalizeYen {
            column: "金額".into(),
        }],
    };
    let normalize = |amount: &str| {
        let grid = Grid {
            columns: vec!["id".into(), "金額".into()],
            rows: vec![vec!["０１".into(), amount.into()]],
        };
        plan.execute(&std::collections::BTreeMap::from([("s".into(), grid)]))
    };
    for (amount, expected) in [
        ("　￥１，０００　", "1000"),
        ("-2,300円", "-2300"),
        ("0", "0"),
        ("18446744073709551615", "18446744073709551615"),
    ] {
        assert_eq!(normalize(amount).unwrap().rows[0], ["０１", expected]);
    }
    for amount in [
        "",
        "円",
        ",123",
        "1,0,00",
        "12,3456",
        "1.00",
        "＋１",
        "¥¥1",
        "1 2",
        "1234,567",
        "18446744073709551616",
    ] {
        assert!(normalize(amount).is_err(), "{amount}");
    }
}
