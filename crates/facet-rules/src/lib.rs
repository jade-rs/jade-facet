#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub executive_at: u64,
}

impl Rule {
    pub fn requires_executive(&self, yen: u64) -> bool {
        yen >= self.executive_at
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn approval_starts_at_the_threshold() {
        let rule = Rule {
            executive_at: 1_000_000,
        };
        assert!(!rule.requires_executive(999_999));
        assert!(rule.requires_executive(1_000_000));
        assert!(rule.requires_executive(u64::MAX));
    }
}
