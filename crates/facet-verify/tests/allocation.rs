use facet_query::{Entry, Query};
use facet_verify::{Allocation, check_allocations};

fn entry(id: &str, group: &str, yen: u64) -> Entry {
    Entry {
        id: id.into(),
        group: group.into(),
        yen,
    }
}

fn pick(payment: &str, sales: &[&str]) -> Allocation {
    Allocation {
        payment: payment.into(),
        sales: sales.iter().map(|s| s.to_string()).collect(),
    }
}

#[test]
fn checks_proposals_without_enumerating_candidates_or_using_ids_as_symbols() {
    let id = "A) (assert false) ;";
    let mut sales = vec![entry(id, "東京", 100)];
    sales.extend((0..101).map(|i| entry(&i.to_string(), "東京", 100)));
    let payments = [entry(id, "東京", 100)];
    let query = Query { min_yen: 100 };
    for choices in [vec![], vec![pick(id, &[id])]] {
        assert!(
            check_allocations(&query, &sales, &payments, &choices)
                .unwrap()
                .issues
                .is_empty()
        );
    }
}

#[test]
fn never_wraps_totals() {
    let sales = [entry("a", "g", u64::MAX), entry("b", "g", 1)];
    let payments = [entry("p", "g", 0)];
    let result = check_allocations(
        &Query { min_yen: 0 },
        &sales,
        &payments,
        &[pick("p", &["a", "b"])],
    )
    .unwrap();
    assert_eq!(result.issues.len(), 1);
    assert_eq!(result.issues[0].code, "amount");
}

#[test]
fn identifies_each_invalid_reference_in_the_proposal() {
    let sales = [entry("a", "g", 2), entry("b", "h", 1)];
    let payments = [entry("p", "g", 2), entry("q", "g", 4)];
    let choices = [
        pick("x", &["y"]),
        pick("q", &["a", "a"]),
        pick("p", &["a"]),
        pick("p", &["b"]),
    ];
    let result = check_allocations(&Query { min_yen: 2 }, &sales, &payments, &choices).unwrap();
    let mut issues = result
        .issues
        .iter()
        .map(|i| (i.code, i.payment.as_str(), i.sale.as_deref()))
        .collect::<Vec<_>>();
    issues.sort();
    assert_eq!(
        issues,
        [
            ("amount", "p", None),
            ("group", "p", Some("b")),
            ("minimum", "p", Some("b")),
            ("reused_payment", "p", None),
            ("reused_sale", "p", Some("a")),
            ("reused_sale", "q", Some("a")),
            ("unknown_payment", "x", None),
            ("unknown_sale", "x", Some("y")),
        ]
    );
}

#[test]
fn checks_choice_size_even_when_amounts_match() {
    let sales = ["a", "b", "c", "d"].map(|id| entry(id, "g", 0));
    for n in 0..=4 {
        let choices = [pick("p", &["a", "b", "c", "d"][..n])];
        let check = check_allocations(
            &Query { min_yen: 0 },
            &sales,
            &[entry("p", "g", 0)],
            &choices,
        )
        .unwrap();
        assert_eq!(check.issues.is_empty(), (1..=3).contains(&n));
    }
}

#[test]
fn rejects_bad_sources_before_checking_choices() {
    let query = Query { min_yen: 2 };
    for rows in [
        vec![entry("a", "g", 1), entry("a", "h", 2)],
        vec![entry(" ", "g", 0)],
        vec![entry("a", "", 0)],
    ] {
        assert!(check_allocations(&query, &rows, &[], &[]).is_err());
        assert!(check_allocations(&query, &[], &rows, &[]).is_err());
    }
}
