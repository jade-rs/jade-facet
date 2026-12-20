mod allocation;
pub use allocation::{Allocation, AllocationCheck, AllocationIssue, check_allocations};
mod table;
pub use table::{TableCheck, Violation, check_table, verify_table_changes};

use facet_rules::{Change, Rule};
use std::io::Write;
use std::process::{Command, Stdio};

/// Find the lowest amount where policy requires approval and the rule skips it.
/// Any violation of this monotone threshold rule must include `required_at`.
pub fn counterexample(rule: Rule, required_at: u64) -> Result<Option<u64>, String> {
    let policy = Rule {
        executive_at: required_at,
    };
    let found = satisfiable(policy, rule, "(and before (not after))")?;
    if found == rule.requires_executive(required_at) {
        return Err("z3 disagrees with the runtime rule".into());
    }
    Ok(found.then_some(required_at))
}

/// Check the exact interval and both decisions against the threshold model over all u64 amounts.
pub fn verified_difference(current: Rule, proposed: Rule) -> Result<Option<Change>, String> {
    let change = current.difference(proposed);
    verify_change(current, proposed, change)?;
    Ok(change)
}

fn verify_change(current: Rule, proposed: Rule, change: Option<Change>) -> Result<(), String> {
    let mismatch = match change {
        None => "(distinct before after)".to_owned(),
        Some(Change {
            from_yen,
            through_yen,
            before,
            after,
        }) => {
            if from_yen > through_yen || before == after {
                return Err("invalid approval difference".into());
            }
            format!(
                "(ite (<= {from_yen} yen {through_yen})
                          (or (distinct before {before}) (distinct after {after}))
                          (distinct before after))"
            )
        }
    };
    if satisfiable(current, proposed, &mismatch)? {
        return Err("z3 found an amount inconsistent with the reported difference".into());
    }
    Ok(())
}

fn satisfiable(current: Rule, proposed: Rule, predicate: &str) -> Result<bool, String> {
    let query = format!(
        "(set-logic QF_LIA)
         (declare-const yen Int)
         (assert (<= 0 yen {}))
         (define-fun before () Bool (>= yen {}))
         (define-fun after () Bool (>= yen {}))
         (assert {predicate})
         (check-sat)",
        u64::MAX,
        current.executive_at,
        proposed.executive_at
    );
    solve(&query)
}

fn solve(query: &str) -> Result<bool, String> {
    interpret(&run_z3(query)?)
}

fn run_z3(query: &str) -> Result<String, String> {
    let mut child = Command::new("z3")
        .args(["-in", "-T:30"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("starting z3: {e}"))?;
    let sent = child.stdin.take().unwrap().write_all(query.as_bytes());
    let output = child
        .wait_with_output()
        .map_err(|e| format!("waiting for z3: {e}"))?;
    sent.map_err(|e| format!("writing to z3: {e}"))?;
    if !output.status.success() || !output.stderr.is_empty() {
        return Err(format!(
            "z3 exited with {}: {}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn interpret(answer: &str) -> Result<bool, String> {
    match answer.trim() {
        "sat" => Ok(true),
        "unsat" => Ok(false),
        _ => Err(format!("inconclusive z3 response: {answer:?}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verify_inclusive_policy_with_z3() {
        for limit in [0, 1_000_000, u64::MAX] {
            assert_eq!(
                counterexample(
                    Rule {
                        executive_at: limit
                    },
                    limit
                ),
                Ok(None)
            );
            if let Some(executive_at) = limit.checked_add(1) {
                assert_eq!(
                    counterexample(Rule { executive_at }, limit),
                    Ok(Some(limit))
                );
            }
        }
        assert_eq!(counterexample(Rule { executive_at: 0 }, u64::MAX), Ok(None));
    }

    #[test]
    fn reject_inconclusive_results() {
        for response in ["unknown", "timeout", "", "unsat\nsat"] {
            assert!(interpret(response).is_err());
        }
    }

    #[test]
    fn verifies_both_directions_and_domain_boundaries() {
        for (low, high) in [
            (0, 1),
            (999_999, 1_000_000),
            (0, u64::MAX),
            (u64::MAX - 1, u64::MAX),
        ] {
            let a = Rule { executive_at: low };
            let b = Rule { executive_at: high };
            let change = Change {
                from_yen: low,
                through_yen: high - 1,
                before: true,
                after: false,
            };
            assert_eq!(verified_difference(a, b), Ok(Some(change)));
            assert_eq!(
                verified_difference(b, a),
                Ok(Some(Change {
                    before: false,
                    after: true,
                    ..change
                }))
            );
            assert_eq!(verified_difference(a, a), Ok(None));
        }
    }

    #[test]
    fn solver_rejects_incorrect_bounds_direction_and_missing_change() {
        let a = Rule { executive_at: 10 };
        let b = Rule { executive_at: 20 };
        let change = a.difference(b).unwrap();
        for wrong in [
            None,
            Some(Change {
                from_yen: 11,
                ..change
            }),
            Some(Change {
                through_yen: 20,
                ..change
            }),
            Some(Change {
                before: false,
                after: true,
                ..change
            }),
        ] {
            assert!(verify_change(a, b, wrong).is_err());
        }
    }
}
