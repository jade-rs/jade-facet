pub mod table;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub executive_at: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct Change {
    pub from_yen: u64,
    pub through_yen: u64,
    pub before: bool,
    pub after: bool,
}

impl Rule {
    pub fn difference(self, proposed: Rule) -> Option<Change> {
        if self == proposed {
            return None;
        }
        let from_yen = self.executive_at.min(proposed.executive_at);
        Some(Change {
            from_yen,
            through_yen: self.executive_at.max(proposed.executive_at) - 1,
            before: self.requires_executive(from_yen),
            after: proposed.requires_executive(from_yen),
        })
    }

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
