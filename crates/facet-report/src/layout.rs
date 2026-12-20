use crate::{COLUMNS, Line};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Column {
    Group,
    Sales,
    Payments,
    Due,
    Paid,
    Difference,
    Matched,
    Executive,
    RuleId,
}

impl Column {
    pub const ALL: [Self; COLUMNS.len()] = [
        Self::Group,
        Self::Sales,
        Self::Payments,
        Self::Due,
        Self::Paid,
        Self::Difference,
        Self::Matched,
        Self::Executive,
        Self::RuleId,
    ];
}

#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Filter {
    #[default]
    All,
    Unmatched,
    Approval,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Layout {
    pub title: String,
    pub columns: Vec<Column>,
    #[serde(default)]
    pub filter: Filter,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Serialize)]
pub struct Rendered {
    pub title: String,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub totals: Vec<String>,
    pub note: String,
}

impl Layout {
    pub fn render(&self, rows: &[Line]) -> Result<Rendered, String> {
        if self.title.trim().is_empty()
            || self.title.chars().count() > 80
            || self.title.chars().any(char::is_control)
        {
            return Err("帳票名を改行なしで1〜80文字で入力してください".into());
        }
        if self.note.chars().count() > 500
            || self
                .note
                .chars()
                .any(|ch| ch.is_control() && !matches!(ch, '\t' | '\n' | '\r'))
        {
            return Err("注記は制御文字を除き500文字以内で入力してください".into());
        }
        if self.columns.is_empty() {
            return Err("表示する列を1つ以上選んでください".into());
        }
        for (i, column) in self.columns.iter().enumerate() {
            if self.columns[..i].contains(column) {
                return Err(format!(
                    "列「{}」が重複しています",
                    COLUMNS[*column as usize]
                ));
            }
        }
        Ok(self.project(rows))
    }

    pub(crate) fn project(&self, rows: &[Line]) -> Rendered {
        let mut due = 0i128;
        let mut paid = 0i128;
        let mut selected = Vec::new();
        for row in rows.iter().filter(|row| match self.filter {
            Filter::All => true,
            Filter::Unmatched => !row.matched,
            Filter::Approval => row.executive,
        }) {
            due += i128::from(row.due);
            paid += i128::from(row.paid);
            let mut cells = row.cells();
            selected.push(
                self.columns
                    .iter()
                    .map(|&col| std::mem::take(&mut cells[col as usize]))
                    .collect(),
            );
        }
        let totals = self
            .columns
            .iter()
            .map(|col| match col {
                Column::Due => due.to_string(),
                Column::Paid => paid.to_string(),
                Column::Difference => (paid - due).to_string(),
                _ => String::new(),
            })
            .collect();
        Rendered {
            title: self.title.clone(),
            columns: self
                .columns
                .iter()
                .map(|&col| COLUMNS[col as usize].to_owned())
                .collect(),
            rows: selected,
            totals,
            note: self.note.clone(),
        }
    }
}
