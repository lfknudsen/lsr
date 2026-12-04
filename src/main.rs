use std::{
    fs::{self, DirEntry},
    io::Error,
    process::exit,
};

struct DirEntries {
    files: Vec<DirEntry>,
    directories: Vec<DirEntry>,
    others: Vec<DirEntry>,
}

fn walk(
    acc: Result<DirEntries, Error>,
    item: Result<DirEntry, Error>,
) -> Result<DirEntries, Error> {
    return acc.and_then(|mut acc| {
        return item.and_then(|item| {
            return item.file_type().map(|t| {
                if t.is_dir() {
                    acc.directories.push(item);
                } else if t.is_file() {
                    acc.files.push(item);
                } else {
                    acc.others.push(item);
                }
                return acc;
            });
        });
    });
}

fn main() {
    let res = fs::read_dir(".");
    match res {
        Err(v) => {
            eprintln!("{}", v);
            exit(1);
        }
        Ok(v) => {
            let acc = DirEntries {
                files: Vec::new(),
                directories: Vec::new(),
                others: Vec::new(),
            };

            let dirs = v.fold(Ok(acc), walk);
        }
    }
}
