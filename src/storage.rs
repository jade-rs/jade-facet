use crate::input;
use jade_facet::{
    Choice,
    book::{Book, View},
};
use std::{
    error::Error,
    fs::{self, File},
    path::Path,
};
use tempfile::NamedTempFile;

const USAGE: &str = "book init DIR JOB.json | book init DIR CONFIG.json SALES.csv PAYMENTS.csv | book show DIR | book confirm DIR REV CHOICES.json | book cancel DIR REV PAYMENT";

pub fn run(args: &[String]) -> Result<View, Box<dyn Error>> {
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
        return Ok(view);
    }
    if action == "show" && params.is_empty() {
        let book: Book = serde_json::from_reader(File::open(path)?)?;
        return Ok(book.view()?);
    }
    let [revision, value] = params else {
        return Err(USAGE.into());
    };
    let expected = revision.parse()?;
    let lock = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("book.lock"))?;
    lock.lock()?;
    let mut book: Book = serde_json::from_reader(File::open(path)?)?;
    let view = match action.as_str() {
        "confirm" => {
            let choices: Vec<Choice> = input::json(value)?;
            book.confirm(expected, &choices)?
        }
        "cancel" => book.cancel(expected, value)?,
        _ => return Err(USAGE.into()),
    };
    if view.revision != expected {
        save(dir, &book, false)?;
    }
    Ok(view)
}

fn save(dir: &Path, book: &Book, initial: bool) -> Result<(), Box<dyn Error>> {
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
