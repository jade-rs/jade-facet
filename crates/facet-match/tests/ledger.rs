use facet_match::{Ledger, Outcome};
use facet_query::{Entry, Query};

fn row(id: &str, group: &str, yen: u64) -> Entry {
    Entry {
        id: id.into(),
        group: group.into(),
        yen,
    }
}

#[test]
fn retries_preserve_source_order_and_do_not_consume_other_candidates() {
    let sales = [row("z", "g", 6), row("a", "g", 4), row("c", "g", 10)];
    let payments = [
        row("first", "g", 10),
        row("second", "g", 10),
        row("third", "g", 6),
    ];
    let mut ledger = Ledger::new(&Query { min_yen: 1 }, &sales, &payments).unwrap();
    assert_eq!(
        ledger.confirm("second", &["a".into(), "z".into()]),
        Ok(Outcome::Confirmed)
    );
    let confirmed = ledger.confirmed();
    assert_eq!(confirmed[0].sales, ["z", "a"]);
    let remaining = ledger.remaining();
    assert_eq!(remaining.len(), 2);
    assert_eq!(remaining[0].candidates, [["c"]]);
    assert!(remaining[1].candidates.is_empty());
    assert_eq!(
        ledger.confirm("second", &["z".into(), "a".into()]),
        Ok(Outcome::Replayed)
    );
    assert!(ledger.confirm("second", &["c".into()]).is_err());
    assert_eq!(ledger.confirmed(), confirmed);
    assert_eq!(ledger.remaining(), remaining);
    assert_eq!(
        ledger.confirm("first", &["c".into()]),
        Ok(Outcome::Confirmed)
    );
    let final_rows = ledger.confirmed();
    assert_eq!(final_rows[0].payment.as_deref(), Some("first"));
    assert_eq!(final_rows[1], confirmed[0]);
    assert!(
        final_rows
            .iter()
            .all(|row| row.matched && row.due == 10 && row.paid == 10)
    );
}

#[test]
fn rejection_does_not_reserve_any_sale() {
    let sales = [row("a", "g", 5), row("b", "g", 5), row("c", "h", 5)];
    let payments = [
        row("p", "g", 5),
        row("q", "g", 10),
        row("r", "g", 5),
        row("s", "h", 5),
    ];
    let mut ledger = Ledger::new(&Query { min_yen: 0 }, &sales, &payments).unwrap();
    ledger.confirm("p", &["b".into()]).unwrap();
    let remaining = ledger.remaining();
    assert!(ledger.confirm("q", &["a".into(), "b".into()]).is_err());
    assert!(ledger.confirm("q", &["a".into(), "a".into()]).is_err());
    assert!(ledger.confirm("r", &["c".into()]).is_err());
    assert!(ledger.confirm("unknown", &[]).is_err());
    assert_eq!(ledger.remaining(), remaining);
    assert_eq!(ledger.confirmed().len(), 1);
    ledger.confirm("r", &["a".into()]).unwrap();
    ledger.confirm("s", &["c".into()]).unwrap();
}
