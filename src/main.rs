use std::{
    fmt,
    fs::{self, DirEntry},
    io::Error,
    process::exit,
};

struct Entry {
    name: String,
    size: String,
}

impl Entry {
    fn new(dir_entry: &DirEntry) -> Entry {
        let filename = dir_entry.file_name();
        let name = filename.to_str().unwrap_or("Unknown name");

        let size_string = dir_entry
            .metadata()
            .map_or(String::from(""), |m| m.len().to_string());
        return Entry {
            name: String::from(name),
            size: size_string,
        };
    }
}

impl fmt::Display for Entry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        return write!(f, "{}", self.name);
    }
}

struct DirEntries {
    max_size_width: usize,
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
            max_size_width: 0,
        };
    }

    fn push(&mut self, item: &DirEntry) {
        let new_entry = Entry::new(item);
        let length = new_entry.size.len();
        if length > self.max_size_width {
            self.max_size_width = length;
        }
        let meta_result = item.file_type();
        match meta_result {
            Err(_) => self.others.push(new_entry),
            Ok(t) => {
                if t.is_file() {
                    self.files.push(new_entry);
                } else if t.is_dir() {
                    self.directories.push(new_entry);
                } else {
                    self.others.push(new_entry);
                }
            }
        }
    }
}

fn walk(
    acc: Result<DirEntries, Error>,
    item: Result<DirEntry, Error>,
) -> Result<DirEntries, Error> {
    return acc.and_then(|mut acc| {
        return item.map(|item| {
            acc.push(&item);
            return acc;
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
                println!("{:>20}   {}", entry.size, entry);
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
