use super::Result;
use crate::{recipe::Recipe, storage};
use jade_facet::{Job, book::Book};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    collections::HashMap,
    fs::{self, File},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Deserialize, Serialize)]
pub struct Summary {
    pub name: String,
    pub created: u128,
}

pub fn initialize(root: &Path) -> Result<()> {
    fs::create_dir_all(root)?;
    if list(root)?.is_empty() {
        let job: Job = serde_json::from_str(include_str!("../../examples/studio.json"))?;
        create(root, "入金照合サンプル", Book::new(job)?, None)?;
    }
    Ok(())
}

pub fn list(root: &Path) -> Result<Vec<(String, Summary)>> {
    let mut books = Vec::new();
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        let id = entry.file_name().to_string_lossy().into_owned();
        if !valid_id(&id) || !entry.file_type()?.is_dir() {
            continue;
        }
        books.push((id, read::<Summary>(&entry.path(), "summary.json")?));
    }
    books.sort_by(|a, b| b.1.created.cmp(&a.1.created).then_with(|| a.0.cmp(&b.0)));
    Ok(books)
}

fn valid_id(id: &str) -> bool {
    id.strip_prefix("book-")
        .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric()))
}

pub fn directory(root: &Path, id: &str) -> Result<PathBuf> {
    let path = root.join(id);
    if !valid_id(id) || !path.symlink_metadata()?.is_dir() {
        return Err("台帳が見つかりません".into());
    }
    Ok(path)
}

pub fn read<T: DeserializeOwned>(dir: &Path, file: &str) -> Result<T> {
    Ok(serde_json::from_reader(File::open(dir.join(file))?)?)
}

fn write(dir: &Path, name: &str, value: &impl Serialize) -> Result<()> {
    let file = File::create_new(dir.join(name))?;
    serde_json::to_writer(&file, value)?;
    file.sync_all()?;
    Ok(())
}

pub fn validate_job(job: &Job) -> Result<()> {
    if job.sales.len() + job.payments.len() > 10_000 {
        return Err("売上と入金を合わせて10,000行までに絞り込んでください".into());
    }
    let mut counts = HashMap::new();
    for sale in job.query.select(&job.sales)? {
        let count = counts.entry(&sale.group).or_insert(0usize);
        *count += 1;
    }
    let mut pairs = 0usize;
    for p in &job.payments {
        let n = counts.get(&p.group).copied().unwrap_or(0);
        pairs += n * n.saturating_sub(1) / 2;
        if pairs > 10_000_000 {
            return Err(
                "候補の探索範囲が広すぎます。グループを分けるか、売上を絞り込んでください".into(),
            );
        }
    }
    job.balances(None)?;
    Ok(())
}

pub fn create(root: &Path, name: &str, book: Book, recipe: Option<&Recipe>) -> Result<String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 80 || name.chars().any(char::is_control) {
        return Err("台帳名を1〜80文字で入力してください".into());
    }
    validate_job(book.job())?;
    book.view()?;
    let temp = tempfile::Builder::new()
        .prefix(".new-")
        .rand_bytes(12)
        .tempdir_in(root)?;
    let dir = temp.path();
    let id = dir
        .file_name()
        .unwrap()
        .to_string_lossy()
        .replace(".new-", "book-");
    let created = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis();
    write(
        dir,
        "summary.json",
        &Summary {
            name: name.to_owned(),
            created,
        },
    )?;
    if let Some(recipe) = recipe {
        write(dir, "recipe.json", recipe)?;
    }
    storage::save(dir, &book, true)?;
    fs::rename(dir, root.join(&id))?;
    #[cfg(unix)]
    File::open(root)?.sync_all()?;
    Ok(id)
}
