//! Replayable transformations over named, rectangular text grids.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

pub const MAX_STEPS: usize = 128;
pub const MAX_ROWS: usize = 100_000;
pub const MAX_COLUMNS: usize = 512;
pub const MAX_CELLS: usize = 1_000_000;
pub const MAX_BYTES: usize = 32 * 1024 * 1024;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Grid {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    pub source: String,
    pub steps: Vec<Step>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Step {
    Append {
        source: String,
    },
    Select {
        columns: Vec<String>,
    },
    Rename {
        column: String,
        name: String,
    },
    Trim {
        column: String,
    },
    NormalizeYen {
        column: String,
    },
    Add {
        name: String,
        value: String,
    },
    Filter {
        column: String,
        comparison: Comparison,
        value: String,
    },
    Join {
        source: String,
        left: String,
        right: String,
    },
    Group {
        key: String,
        value: String,
    },
    Pivot {
        key: String,
        attribute: String,
        value: String,
    },
    Unpivot {
        key: String,
        attribute: String,
        value: String,
    },
    Sort {
        column: String,
        descending: bool,
    },
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Comparison {
    Eq,
    Ne,
    Contains,
    Ge,
    Le,
}

impl Plan {
    /// Runs steps in order against immutable sources. Errors identify the failed step, starting at one.
    pub fn execute(&self, sources: &BTreeMap<String, Grid>) -> Result<Grid, String> {
        if self.steps.len() > MAX_STEPS {
            return Err(format!("plan exceeds {MAX_STEPS} steps"));
        }
        let mut grid = source(sources, &self.source)?.clone();
        for (i, step) in self.steps.iter().enumerate() {
            grid = step
                .apply(grid, sources)
                .map_err(|e| format!("step {}: {e}", i + 1))?;
        }
        Ok(grid)
    }
}

fn source<'a>(sources: &'a BTreeMap<String, Grid>, name: &str) -> Result<&'a Grid, String> {
    if name.trim().is_empty() {
        return Err("blank source name".into());
    }
    let grid = sources
        .get(name)
        .ok_or_else(|| format!("unknown source {name:?}"))?;
    grid.validate()
        .map_err(|e| format!("source {name:?}: {e}"))?;
    Ok(grid)
}

fn check_size(width: usize, height: usize, bytes: usize) -> Result<(), String> {
    if width == 0 || width > MAX_COLUMNS {
        return Err(format!("expected 1 to {MAX_COLUMNS} columns"));
    }
    if height > MAX_ROWS || height * width > MAX_CELLS {
        return Err(format!("grid exceeds {MAX_ROWS} rows or {MAX_CELLS} cells"));
    }
    if bytes > MAX_BYTES {
        return Err(format!("grid exceeds {MAX_BYTES} bytes"));
    }
    Ok(())
}

fn check_names(columns: &[String]) -> Result<(), String> {
    check_size(columns.len(), 0, columns.iter().map(String::len).sum())?;
    let mut seen = HashSet::new();
    for name in columns {
        if name.trim().is_empty() {
            return Err("blank column name".into());
        }
        if !seen.insert(name) {
            return Err(format!("duplicate column {name:?}"));
        }
    }
    Ok(())
}

impl Grid {
    fn data_bytes(&self) -> usize {
        self.rows.iter().flatten().map(String::len).sum()
    }

    fn bytes(&self) -> usize {
        self.columns.iter().map(String::len).sum::<usize>() + self.data_bytes()
    }

    /// Checks names, row widths and the per-grid limits without modifying the input.
    pub fn validate(&self) -> Result<(), String> {
        check_names(&self.columns)?;
        let width = self.columns.len();
        check_size(width, self.rows.len(), 0)?;
        for (i, row) in self.rows.iter().enumerate() {
            if row.len() != width {
                return Err(format!(
                    "row {}: expected {width} cells, got {}",
                    i + 1,
                    row.len()
                ));
            }
        }
        check_size(width, self.rows.len(), self.bytes())
    }

    fn index(&self, column: &str) -> Result<usize, String> {
        self.columns
            .iter()
            .position(|c| c == column)
            .ok_or_else(|| format!("unknown column {column:?}"))
    }

    fn indices(&self, columns: &[String]) -> Result<Vec<usize>, String> {
        columns.iter().map(|c| self.index(c)).collect()
    }
}

struct Output {
    grid: Grid,
    bytes: usize,
}

impl Output {
    fn new(columns: Vec<String>) -> Result<Self, String> {
        check_names(&columns)?;
        Ok(Self {
            bytes: columns.iter().map(String::len).sum(),
            grid: Grid {
                columns,
                rows: Vec::new(),
            },
        })
    }

    fn push<'a>(&mut self, cells: impl IntoIterator<Item = &'a str>) -> Result<(), String> {
        let row: Vec<_> = cells.into_iter().collect();
        debug_assert_eq!(row.len(), self.grid.columns.len());
        self.bytes += row.iter().map(|s| s.len()).sum::<usize>();
        check_size(row.len(), self.grid.rows.len() + 1, self.bytes)?;
        self.grid
            .rows
            .push(row.into_iter().map(String::from).collect());
        Ok(())
    }
}

impl Step {
    fn apply(&self, mut grid: Grid, sources: &BTreeMap<String, Grid>) -> Result<Grid, String> {
        match self {
            Self::Append { source: name } => {
                let other = source(sources, name)?;
                if other.columns.len() != grid.columns.len() {
                    return Err("append requires the same column names".into());
                }
                let indices = other.indices(&grid.columns)?;
                check_size(
                    grid.columns.len(),
                    grid.rows.len() + other.rows.len(),
                    grid.bytes() + other.data_bytes(),
                )?;
                grid.rows.extend(
                    other
                        .rows
                        .iter()
                        .map(|row| indices.iter().map(|&i| row[i].clone()).collect()),
                );
            }
            Self::Select { columns } => {
                check_names(columns)?;
                let indices = grid.indices(columns)?;
                grid.columns = columns.clone();
                for row in &mut grid.rows {
                    *row = indices
                        .iter()
                        .map(|&i| std::mem::take(&mut row[i]))
                        .collect();
                }
            }
            Self::Rename { column, name } => {
                let i = grid.index(column)?;
                grid.columns[i] = name.clone();
                grid.validate()?;
            }
            Self::Trim { column } => {
                let i = grid.index(column)?;
                for row in &mut grid.rows {
                    row[i] = row[i].trim().to_owned();
                }
            }
            Self::NormalizeYen { column } => {
                let i = grid.index(column)?;
                for (n, row) in grid.rows.iter_mut().enumerate() {
                    row[i] = yen_digits(&row[i]).ok_or_else(|| {
                        format!("{}行目の「{column}」を整数の円額に変換できません", n + 2)
                    })?;
                }
            }
            Self::Add { name, value } => {
                grid.columns.push(name.clone());
                check_names(&grid.columns)?;
                let bytes = value.len().saturating_mul(grid.rows.len());
                check_size(
                    grid.columns.len(),
                    grid.rows.len(),
                    grid.bytes().saturating_add(bytes),
                )?;
                for row in &mut grid.rows {
                    row.push(value.clone());
                }
            }
            Self::Filter {
                column,
                comparison,
                value,
            } => {
                let i = grid.index(column)?;
                match comparison {
                    Comparison::Eq => grid.rows.retain(|row| &row[i] == value),
                    Comparison::Ne => grid.rows.retain(|row| &row[i] != value),
                    Comparison::Contains => grid.rows.retain(|row| row[i].contains(value)),
                    Comparison::Ge | Comparison::Le => {
                        let threshold = value
                            .parse::<i64>()
                            .map_err(|_| "expected an i64 filter value")?;
                        let mut kept = Vec::new();
                        for (n, row) in grid.rows.into_iter().enumerate() {
                            let x = integer(&row[i], column, n)?;
                            if (*comparison == Comparison::Ge && x >= threshold)
                                || (*comparison == Comparison::Le && x <= threshold)
                            {
                                kept.push(row);
                            }
                        }
                        grid.rows = kept;
                    }
                }
            }
            Self::Join {
                source: name,
                left,
                right,
            } => {
                return grid.join(source(sources, name)?, left, right);
            }
            Self::Group { key, value } => return grid.group(key, value),
            Self::Pivot {
                key,
                attribute,
                value,
            } => return grid.pivot(key, attribute, value),
            Self::Unpivot {
                key,
                attribute,
                value,
            } => {
                let i = grid.index(key)?;
                if grid.columns.len() < 2 {
                    return Err("unpivot needs a column besides the key".into());
                }
                let mut output = Output::new(vec![key.clone(), attribute.clone(), value.clone()])?;
                for row in &grid.rows {
                    for (j, name) in grid.columns.iter().enumerate() {
                        if j != i {
                            output.push([row[i].as_str(), name.as_str(), row[j].as_str()])?;
                        }
                    }
                }
                return Ok(output.grid);
            }
            Self::Sort { column, descending } => {
                let i = grid.index(column)?;
                grid.rows.sort_by(|a, b| {
                    if *descending {
                        b[i].cmp(&a[i])
                    } else {
                        a[i].cmp(&b[i])
                    }
                });
            }
        }
        Ok(grid)
    }
}

fn yen_digits(cell: &str) -> Option<String> {
    let value: String = cell
        .trim()
        .chars()
        .map(|c| match c {
            '０'..='９' => (b'0' + (c as u32 - '０' as u32) as u8) as char,
            '，' => ',',
            '￥' => '¥',
            '－' => '-',
            _ => c,
        })
        .collect();
    let signed = value.strip_suffix('円').unwrap_or(&value).trim_end();
    let negative = signed.starts_with('-');
    let number = signed.strip_prefix('-').unwrap_or(signed);
    let number = number.strip_prefix('¥').unwrap_or(number).trim_start();
    if !number.bytes().all(|c| c.is_ascii_digit() || c == b',') {
        return None;
    }
    if number.contains(',') {
        let mut groups = number.split(',');
        if !(1..=3).contains(&groups.next()?.len()) || groups.any(|g| g.len() != 3) {
            return None;
        }
    }
    let n = number.replace(',', "").parse::<u64>().ok()?;
    Some(if negative {
        (-i128::from(n)).to_string()
    } else {
        n.to_string()
    })
}

fn integer(cell: &str, column: &str, row: usize) -> Result<i64, String> {
    cell.parse()
        .map_err(|_| format!("row {}, column {column:?}: expected an i64", row + 1))
}

impl Grid {
    fn join(&self, other: &Grid, left: &str, right: &str) -> Result<Grid, String> {
        let l = self.index(left)?;
        let r = other.index(right)?;
        let extra: Vec<_> = (0..other.columns.len()).filter(|&i| i != r).collect();
        let mut columns = self.columns.clone();
        columns.extend(extra.iter().map(|&i| other.columns[i].clone()));
        let mut output = Output::new(columns)?;

        let mut matches = HashMap::<_, Vec<_>>::new();
        for row in &other.rows {
            matches.entry(&row[r]).or_default().push(row);
        }
        for row in &self.rows {
            let cells = row.iter().map(String::as_str);
            if let Some(rows) = matches.get(&row[l]) {
                for matched in rows {
                    output.push(
                        cells
                            .clone()
                            .chain(extra.iter().map(|&i| matched[i].as_str())),
                    )?;
                }
            } else {
                output.push(cells.chain(std::iter::repeat_n("", extra.len())))?;
            }
        }
        Ok(output.grid)
    }

    fn group(&self, key: &str, value: &str) -> Result<Grid, String> {
        let k = self.index(key)?;
        let v = self.index(value)?;
        let mut output = Output::new(vec![key.to_owned(), value.to_owned()])?;
        let mut index = HashMap::new();
        let mut totals = Vec::new();
        for (n, row) in self.rows.iter().enumerate() {
            let i = *index.entry(&row[k]).or_insert_with(|| {
                totals.push((&row[k], 0i64));
                totals.len() - 1
            });
            let (_, total) = &mut totals[i];
            *total = total
                .checked_add(integer(&row[v], value, n)?)
                .ok_or_else(|| format!("row {}: group sum exceeds i64 range", n + 1))?;
        }
        for (name, sum) in totals {
            output.push([name.as_str(), &sum.to_string()])?;
        }
        Ok(output.grid)
    }

    fn pivot(&self, key: &str, attribute: &str, value: &str) -> Result<Grid, String> {
        let k = self.index(key)?;
        let a = self.index(attribute)?;
        let v = self.index(value)?;
        if k == a || a == v || v == k {
            return Err("pivot requires distinct key, attribute and value columns".into());
        }
        let mut columns = vec![key.to_owned()];
        let mut attributes = HashMap::new();
        for row in &self.rows {
            attributes.entry(&row[a]).or_insert_with(|| {
                columns.push(row[a].clone());
                columns.len() - 1
            });
            check_size(columns.len(), 0, 0)?;
        }
        let width = columns.len();
        let mut output = Output::new(columns)?;
        let mut index = HashMap::new();
        let mut rows = Vec::<Vec<Option<&str>>>::new();
        for (n, row) in self.rows.iter().enumerate() {
            let next = rows.len();
            let i = *index.entry(&row[k]).or_insert(next);
            if i == next {
                check_size(width, next + 1, 0)?;
                let mut cells = vec![None; width];
                cells[0] = Some(row[k].as_str());
                rows.push(cells);
            }
            let j = attributes[&row[a]];
            if rows[i][j].replace(&row[v]).is_some() {
                return Err(format!("row {}: duplicate pivot key and attribute", n + 1));
            }
        }
        for row in rows {
            output.push(row.into_iter().map(Option::unwrap_or_default))?;
        }
        Ok(output.grid)
    }
}
