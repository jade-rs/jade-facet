use facet_rules::Rule;
use std::io::Write;
use std::process::{Command, Stdio};

/// Find the lowest amount where policy requires approval and the rule skips it.
/// Any violation of this monotone threshold rule must include `required_at`.
pub fn counterexample(rule: Rule, required_at: u64) -> Result<Option<u64>, String> {
    let query = format!(
        "(set-logic QF_LIA)
         (declare-const yen Int)
         (assert (<= 0 yen {}))
         (assert (>= yen {required_at}))
         (assert (not (>= yen {})))
         (check-sat)",
        u64::MAX,
        rule.executive_at
    );
    let mut child = Command::new("z3")
        .args(["-in", "-T:5"])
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
    interpret(&String::from_utf8_lossy(&output.stdout), rule, required_at)
}

fn interpret(answer: &str, rule: Rule, required_at: u64) -> Result<Option<u64>, String> {
    match (answer.trim(), rule.requires_executive(required_at)) {
        ("unsat", true) => Ok(None),
        ("sat", false) => Ok(Some(required_at)),
        ("sat" | "unsat", _) => Err("z3 disagrees with the runtime rule".into()),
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
    fn reject_inconclusive_or_inconsistent_results() {
        let rule = Rule { executive_at: 1 };
        for response in ["unknown", "timeout", "", "unsat\nsat", "sat"] {
            assert!(interpret(response, rule, 1).is_err());
        }
        assert!(interpret("unsat", rule, 0).is_err());
    }
}
