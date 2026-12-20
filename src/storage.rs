use crate::input;
use jade_facet::{
    Choice,
    book::{Audit, Book, Update, View},
};
use serde_json::to_string_pretty;
use std::{
    error::Error,
    fs::{self, File},
    path::Path,
    time::SystemTime,
};
use tempfile::NamedTempFile;

pub(crate) const USAGE: &str = r#"jade-facet book
  init DIR JOB.json
  init DIR CONFIG.json SALES.csv PAYMENTS.csv
  show DIR [REV]
  history DIR
  decide DIR TABLE.json [REV]
  diff-table DIR OLD.json NEW.json [REV]
  diff-rule DIR RULE.json [REV]
  check DIR TRUSTED.json
  set-table DIR REV TABLE.json [--actor NAME]
  restore DIR REV TARGET [--actor NAME]
  confirm DIR REV CHOICES.json [--actor NAME]
  cancel DIR REV PAYMENT [--actor NAME]

Writes require the latest revision shown by 'book show DIR'."#;

pub fn run(args: &[String]) -> Result<String, Box<dyn Error>> {
    let [action, directory, params @ ..] = args else {
        return Err(USAGE.into());
    };
    let dir = Path::new(directory);
    let path = dir.join("book.json");
    if action == "init" {
        let book = Book::new(input::load(params)?)?;
        let view = book.view()?;
        fs::create_dir_all(dir)?;
        save(dir, &book, true)?;
        return Ok(to_string_pretty(&view)?);
    }
    if matches!(
        action.as_str(),
        "show" | "history" | "check" | "diff-rule" | "decide" | "diff-table"
    ) {
        let book: Book = serde_json::from_reader(File::open(path)?)?;
        return Ok(match (action.as_str(), params) {
            ("show", rest) if rest.len() <= 1 => to_string_pretty(&view(&book, rest)?)?,
            ("decide", [table, rest @ ..]) if rest.len() <= 1 => {
                let view = view(&book, rest)?;
                let revision = view.revision;
                let confirmed = view.decide(&input::json(table)?)?;
                to_string_pretty(&serde_json::json!({"revision":revision,"confirmed":confirmed}))?
            }
            ("diff-table", [old, new, rest @ ..]) if rest.len() <= 1 => to_string_pretty(
                &view(&book, rest)?.diff_table(&input::json(old)?, &input::json(new)?)?,
            )?,
            ("diff-rule", [rule, rest @ ..]) if rest.len() <= 1 => {
                let revision = rest.first().map(|rev| rev.parse()).transpose()?;
                to_string_pretty(&book.diff_rule(input::json(rule)?, revision)?)?
            }
            ("check", [baseline]) => {
                let trusted: Book = input::json(baseline)?;
                let revision = book.check_against(&trusted)?;
                to_string_pretty(&serde_json::json!({"checked_through": revision}))?
            }
            ("history", []) => to_string_pretty(&book.history()?)?,
            _ => return Err(USAGE.into()),
        });
    }
    let (revision, value, actor) = match params {
        [revision, value] => (revision, value, None),
        [revision, value, flag, name] if flag == "--actor" => (revision, value, Some(name.clone())),
        _ => return Err(USAGE.into()),
    };
    let choices: Vec<Choice>;
    let table;
    let update = match action.as_str() {
        "confirm" => {
            choices = input::json(value)?;
            Update::Confirm(&choices)
        }
        "set-table" => {
            table = input::json(value)?;
            Update::Policy(&table)
        }
        "restore" => Update::Restore(value.parse()?),
        "cancel" => Update::Cancel(value),
        _ => return Err(USAGE.into()),
    };
    Ok(to_string_pretty(&commit(
        dir,
        revision.parse()?,
        update,
        actor,
    )?)?)
}

pub(crate) fn commit(
    dir: &Path,
    expected: u64,
    update: Update<'_>,
    actor: Option<String>,
) -> Result<View, Box<dyn Error>> {
    let lock = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("book.lock"))?;
    lock.lock()?;
    let mut book: Book = serde_json::from_reader(File::open(dir.join("book.json"))?)?;
    let audit = Audit {
        actor,
        recorded_at_ms: SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)?
            .as_millis()
            .try_into()?,
    };
    let view = book.update(expected, update, Some(audit))?;
    if view.revision != expected {
        save(dir, &book, false)?;
    }
    Ok(view)
}

pub(crate) fn save(dir: &Path, book: &Book, initial: bool) -> Result<(), Box<dyn Error>> {
    let mut file = NamedTempFile::new_in(dir)?;
    serde_json::to_writer(&mut file, book)?;
    file.as_file().sync_all()?;
    let path = dir.join("book.json");
    if initial {
        file.persist_noclobber(path)?;
    } else {
        file.persist(path)?;
    }
    #[cfg(unix)]
    File::open(dir)?.sync_all()?;
    Ok(())
}

fn view(book: &Book, revision: &[String]) -> Result<jade_facet::book::View, Box<dyn Error>> {
    Ok(match revision.first() {
        Some(rev) => book.at(rev.parse()?)?,
        None => book.view()?,
    })
}
