use facet_report::{Column, Filter, Layout, Line};

fn lines() -> [Line; 3] {
    let line = |group: &str, paid, executive| Line {
        group: group.into(),
        sales: vec!["A".into(), "B".into()],
        payments: vec!["P".into()],
        due: 100,
        paid,
        matched: paid == 100,
        executive,
        rule_id: "<rule>".into(),
    };
    [
        line("X", 110, false),
        line("Y", 100, true),
        line("Z", 80, true),
    ]
}

fn layout(filter: Filter) -> Layout {
    Layout {
        title: "照合表".into(),
        columns: vec![Column::Difference, Column::Group, Column::Paid],
        filter,
        note: String::new(),
    }
}

#[test]
fn filters_keep_source_order_and_total_only_displayed_amounts() {
    let rows = lines();
    let all = layout(Filter::All).render(&rows).unwrap();
    assert_eq!(all.columns, ["差額（円）", "グループ", "入金額（円）"]);
    assert_eq!(all.totals, ["-10", "", "290"]);

    let unmatched = layout(Filter::Unmatched).render(&rows).unwrap();
    assert_eq!(unmatched.rows, [["10", "X", "110"], ["-20", "Z", "80"]]);
    assert_eq!(unmatched.totals, ["-10", "", "190"]);
    let approval = layout(Filter::Approval).render(&rows).unwrap();
    assert_eq!(approval.rows, [["0", "Y", "100"], ["-20", "Z", "80"]]);
    assert_eq!(approval.totals, ["-20", "", "180"]);
    let empty = layout(Filter::Approval).render(&rows[..1]).unwrap();
    assert!(empty.rows.is_empty());
    assert_eq!(empty.totals, ["0", "", "0"]);
}

#[test]
fn rejects_blank_long_or_control_text_and_invalid_column_sets() {
    let mut report = layout(Filter::All);
    for title in ["　".into(), "A\nB".into(), "表".repeat(81)] {
        report.title = title;
        assert!(report.render(&[]).is_err());
    }
    report.title = "表".repeat(80);
    for note in ["\0".into(), "文".repeat(501)] {
        report.note = note;
        assert!(report.render(&[]).is_err());
    }
    report.note = "文\n".repeat(250);
    assert!(report.render(&[]).is_ok());
    report.columns.push(Column::Difference);
    assert!(report.render(&[]).is_err());
    report.columns.clear();
    assert!(report.render(&[]).is_err());
}

#[test]
fn printed_text_is_escaped_and_excluded_data_stays_out() {
    let mut report = layout(Filter::Approval);
    report.columns = vec![Column::Group, Column::RuleId];
    report.title = "<script>".into();
    report.note = "<img src=x>\n&".into();
    let mut rows = lines();
    rows[0].group = "excluded".into();
    rows[1].sales = vec!["hidden".into()];
    let html = report.render(&rows).unwrap().html("<caption>");
    for text in [
        "&lt;script&gt;",
        "&lt;caption&gt;",
        "&lt;img src=x&gt;\n&amp;",
        "&lt;rule&gt;",
        "合計　2件",
    ] {
        assert!(html.contains(text), "{text}");
    }
    for text in [
        "<script>",
        "<img",
        "<rule>",
        "excluded",
        "hidden",
        "差額",
        "役員承認",
    ] {
        assert!(!html.contains(text), "{text}");
    }
}

#[test]
fn totals_can_exceed_the_largest_individual_amount() {
    let mut rows = lines();
    for row in &mut rows {
        row.due = u64::MAX;
        row.paid = 0;
    }
    let mut report = layout(Filter::All);
    report.columns = vec![Column::Due, Column::Difference];
    let output = report.render(&rows).unwrap();
    assert_eq!(
        output.totals,
        ["55340232221128654845", "-55340232221128654845"]
    );
}
