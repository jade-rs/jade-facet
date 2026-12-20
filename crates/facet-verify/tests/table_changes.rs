use facet_rules::table::{Row, Table, TableChange};
use facet_verify::verify_table_changes;

fn row(id: &str, from_yen: u64, through_yen: u64, matched: Option<bool>, executive: bool) -> Row {
    Row {
        id: id.into(),
        from_yen,
        through_yen,
        matched,
        executive,
    }
}

fn tables() -> (Table, Table) {
    let current = Table {
        rows: vec![
            row("low", 0, 9, None, false),
            row("high", 10, u64::MAX, None, true),
        ],
    };
    let proposed = Table {
        rows: vec![
            row("unmatched", 0, u64::MAX, Some(false), true),
            row("matched low", 0, 9, Some(true), false),
            row("matched high", 10, u64::MAX - 1, Some(true), true),
            row("last", u64::MAX, u64::MAX, Some(true), false),
        ],
    };
    (current, proposed)
}

#[test]
fn verifies_both_statuses_and_directions_and_ignores_row_identity() {
    let (a, b) = tables();
    for (current, proposed) in [(&a, &b), (&b, &a)] {
        let changes = current
            .compile()
            .unwrap()
            .changes(&proposed.compile().unwrap());
        verify_table_changes(current, proposed, &changes).unwrap();
    }
    let mut renamed = a.clone();
    renamed.rows[0].id = "changed".into();
    verify_table_changes(&a, &renamed, &[]).unwrap();
}

#[test]
fn exposes_a_concrete_witness_for_omissions_extra_amounts_status_and_direction() {
    let (a, b) = tables();
    let witness = |mutate: fn(&mut Vec<TableChange>), yen: u64, matched: bool| {
        let mut changes = a.compile().unwrap().changes(&b.compile().unwrap());
        mutate(&mut changes);
        let err = verify_table_changes(&a, &b, &changes).unwrap_err();
        assert!(
            err.contains(&format!("matched={matched}, yen={yen}")),
            "{err}"
        );
    };
    witness(|v| v.truncate(1), u64::MAX, true);
    witness(|v| v[0].from_yen = 1, 0, false);
    witness(|v| v[0].through_yen = 10, 10, false);
    witness(
        |v| {
            v.push(TableChange {
                matched: false,
                ..v[1]
            })
        },
        u64::MAX,
        false,
    );
    witness(
        |v| {
            v[1] = TableChange {
                before: false,
                after: true,
                ..v[1]
            }
        },
        u64::MAX,
        true,
    );
    witness(|v| v.push(TableChange { ..v[1] }), u64::MAX, true);
}

#[test]
fn rejects_incomplete_tables_and_empty_or_unchanged_intervals() {
    let (a, b) = tables();
    let gap = Table { rows: vec![] };
    assert!(verify_table_changes(&gap, &b, &[]).is_err());
    assert!(verify_table_changes(&a, &gap, &[]).is_err());
    for (from_yen, through_yen, after) in [(1, 0, true), (0, 1, false)] {
        let change = TableChange {
            matched: false,
            from_yen,
            through_yen,
            before: false,
            after,
        };
        assert!(verify_table_changes(&a, &a, &[change]).is_err());
    }
}
