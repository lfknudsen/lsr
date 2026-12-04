use std::{
    fmt,
    fs::{self, DirEntry},
    io::Error,
    process::exit,
};

struct Entry {
    dir_entry: DirEntry,
}

impl Entry {
    fn new(dir_entry: DirEntry) -> Entry {
        return Entry {
            dir_entry: dir_entry,
        };
    }
}

impl fmt::Display for Entry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let path = self.dir_entry.path();
        let s: String = String::from(path.to_str().unwrap_or("./Unknown"));
        let without_prefix = s.get(2..).unwrap_or("Unknown");
        return write!(f, "{}", without_prefix);
    }
}

struct DirEntries {
    files: Vec<Entry>,
    directories: Vec<Entry>,
    others: Vec<Entry>,
}

impl DirEntries {
    fn new() -> DirEntries {
        return DirEntries {
            files: Vec::new(),
            directories: Vec::new(),
            others: Vec::new(),
        };
    }
}

fn walk(
    acc: Result<DirEntries, Error>,
    item: Result<DirEntry, Error>,
) -> Result<DirEntries, Error> {
    return acc.and_then(|mut acc| {
        return item.and_then(|item| {
            return item.file_type().map(|t| {
                if t.is_dir() {
                    acc.directories.push(Entry::new(item));
                } else if t.is_file() {
                    acc.files.push(Entry::new(item));
                } else {
                    acc.others.push(Entry::new(item));
                }
                return acc;
            });
        });
    });
}

fn main() {
    let res = fs::read_dir(".")
        .and_then(|v| v.fold(Ok(DirEntries::new()), walk))
        .map(|entries| {
            entries.directories.iter().for_each(|entry: &Entry| {
                println!("\x1b[94m{}\x1b[0m", entry);
            });
            entries.files.iter().for_each(|entry| {
                println!("{}", entry);
            });
            entries.others.iter().for_each(|entry| {
                println!("\x1b[95m{}\x1b[0m", entry);
            });
        });
    match res {
        Err(v) => {
            eprintln!("{}", v);
            exit(1);
        }
        _ => (),
    };
}
