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

    fn size(&self) -> u64 {
        match self.dir_entry.metadata() {
            Ok(meta) => return meta.len(),
            Err(_) => 0,
        }
    }
}

impl fmt::Display for Entry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let filename = self.dir_entry.file_name();
        let output = filename.to_str().unwrap_or("Unknown name");
        return write!(f, "{}", output);
    }
}

struct DirEntries {
    files: Vec<Entry>,
    directories: Vec<Entry>,
    others: Vec<Entry>,
    max_size_width: usize,
}

impl DirEntries {
    fn new() -> DirEntries {
        return DirEntries {
            files: Vec::new(),
            directories: Vec::new(),
            others: Vec::new(),
            max_size_width: 0,
        };
    }

    fn push(&mut self, item: DirEntry) {
        let sz = match item.metadata() {
            Ok(meta) => meta.len(),
            Err(_) => 0,
        };
        let length = sz.to_string().len();
        if length > self.max_size_width {
            self.max_size_width = length;
        }
    }
}

fn walk(
    acc: Result<DirEntries, Error>,
    item: Result<DirEntry, Error>,
) -> Result<DirEntries, Error> {
    return acc.and_then(|mut acc| {
        return item.and_then(|item| {
            return item.file_type().map(|t| {
                let sz = item.metadata().map_or(0, |m| m.len());
                let length = sz.to_string().len();
                if length > acc.max_size_width {
                    acc.max_size_width = length;
                }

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
            // 20 = max # of digits in 64-bit integer

            entries.directories.iter().for_each(|entry: &Entry| {
                println!("{:>20}   \x1b[94m{}\x1b[0m", "", entry);
            });
            entries.files.iter().for_each(|entry| {
                println!("{:>20}   {}", entry.size(), entry);
            });
            entries.others.iter().for_each(|entry| {
                println!("{:>20}   \x1b[95m{}\x1b[0m", "", entry);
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
