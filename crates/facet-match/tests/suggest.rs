use facet_match::suggest;
use facet_query::{Entry, Query};

fn row(id: &str, group: &str, yen: u64) -> Entry {
    Entry {
        id: id.into(),
        group: group.into(),
        yen,
    }
}

#[test]
fn compares_every_small_input_with_subset_enumeration() {
    let payments: Vec<_> = (0..=8).map(|n| row(&n.to_string(), "g", n)).collect();
    for code in 0..81 {
        let sales: Vec<_> = ["z", "b", "a", "d"]
            .into_iter()
            .enumerate()
            .map(|(i, id)| row(id, "g", code / 3u64.pow(i as u32) % 3))
            .collect();
        let actual = suggest(&Query { min_yen: 0 }, &sales, &payments).unwrap();
        let mut subsets: Vec<Vec<usize>> = (1..15)
            .map(|mask| (0..4).filter(|i| mask & (1 << i) != 0).collect())
            .collect();
        subsets.sort_by_key(|s| (s.len(), s.clone()));
        let mut expected = vec![Vec::new(); payments.len()];
        for subset in subsets {
            let amount: u64 = subset.iter().map(|&i| sales[i].yen).sum();
            let ids: Vec<_> = subset.iter().map(|&i| sales[i].id.clone()).collect();
            expected[amount as usize].push(ids);
        }
        assert_eq!(
            actual.into_iter().map(|s| s.candidates).collect::<Vec<_>>(),
            expected,
            "{sales:?}"
        );
    }
}

#[test]
fn checks_filters_groups_and_overflow_without_summing_all_rows() {
    let sales = [
        row("a", "g", u64::MAX),
        row("b", "g", 1),
        row("c", "g", 0),
        row("d", "other", 1),
    ];
    let payments = [row("z", "g", 1), row("a", "g", u64::MAX), row("b", "g", 0)];
    let rows = suggest(&Query { min_yen: 1 }, &sales, &payments).unwrap();
    assert_eq!(rows[0].candidates, [["b"]]);
    assert_eq!(rows[1].candidates, [["a"]]);
    assert!(rows[2].candidates.is_empty());
}

#[test]
fn rejects_invalid_rows_even_if_filtered_out() {
    let query = Query { min_yen: 2 };
    let duplicates = [row("x", "g", 1), row("x", "g", 1)];
    assert!(suggest(&query, &duplicates, &[]).is_err());
    assert!(suggest(&query, &[], &duplicates).is_err());
    assert!(suggest(&query, &[], &[row("x", " ", 1)]).is_err());
}

#[test]
fn rejects_excess_candidates_instead_of_returning_a_partial_list() {
    let sales: Vec<_> = (0..101).map(|i| row(&i.to_string(), "g", 1)).collect();
    let query = Query { min_yen: 0 };
    let payments = [row("p", "g", 1)];
    assert_eq!(
        suggest(&query, &sales[..100], &payments).unwrap()[0]
            .candidates
            .len(),
        100
    );
    assert!(suggest(&query, &sales, &payments).is_err());
}
