use std::{
    cmp::Ordering, fmt, fs::{self, DirEntry}, io::Error, process::exit,
};

struct Entry {
    name: String,
    len:  u64,
}

impl Entry {
    fn new(dir_entry: &DirEntry) -> Entry {
        let filename = dir_entry.file_name();
        let name = filename.to_str().unwrap_or("Unknown name");

        let sz = dir_entry
            .metadata()
            .map_or(0, |m| m.len());
        return Entry {
            name: String::from(name),
            len: sz,
        };
    }
}

impl fmt::Display for Entry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        return write!(f, "{}", self.name);
    }
}

fn compare_name_asc(a: &Entry, b: &Entry) -> Ordering {
    a.name.cmp(&b.name)
}

fn compare_name_des(a: &Entry, b: &Entry) -> Ordering {
    compare_name_asc(b, a)
}

fn compare_size_asc(a: &Entry, b: &Entry) -> Ordering {
    a.len.cmp(&b.len)
}

fn compare_size_des(a: &Entry, b: &Entry) -> Ordering {
    compare_size_asc(b, a)
}

fn count_digits(mut num: u64) -> usize {
    let mut output = 1;
    while num >= 10 {
        output += 1;
        num /= 10;
    }
    output
}

struct DirEntries {
    max_size_width: usize,
    files: Vec<Entry>,
    directories: Vec<Entry>,
    others: Vec<Entry>,
    filter: Filter,
}

impl DirEntries {
    fn new(filter: Filter) -> DirEntries {
        return DirEntries {
            files:          Vec::new(),
            directories:    Vec::new(),
            others:         Vec::new(),
            max_size_width: 0,
            filter:         filter,
        };
    }

    fn push(&mut self, item: &DirEntry) {
        let meta_result = item.file_type();
        match meta_result {
            Err(_) => (),
            Ok(t) => {
                if self.filter != Filter::Dirs && t.is_file() {
                    let new_entry = Entry::new(item);
                    let digits = count_digits(new_entry.len);
                    if digits > self.max_size_width {
                        self.max_size_width = digits;
                    }
                    self.files.push(new_entry);
                } else if self.filter != Filter::Files && t.is_dir() {
                    let new_entry = Entry::new(item);
                    let digits = count_digits(new_entry.len);
                    if digits > self.max_size_width {
                        self.max_size_width = digits;
                    }
                    self.directories.push(new_entry);
                } else if self.filter == Filter::All {
                    let new_entry = Entry::new(item);
                    let digits = count_digits(new_entry.len);
                    if digits > self.max_size_width {
                        self.max_size_width = digits;
                    }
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

#[derive(PartialEq)]
enum Filter {
    All = 0,
    Files = 1,
    Dirs = 2,
}

fn main() {
    let args = std::env::args().skip(1).collect::<Vec<String>>();
    let mut sort_choice: fn(&Entry, &Entry) -> std::cmp::Ordering = compare_name_asc;
    let mut filter: Filter = Filter::All;
    let mut next = 0;
    if args.len() > 0 {
        if args[next] == "-h" || args[next] == "--help" {
            println!("Usage: lsr [OPTIONS]
     
Options:
-h, --help          Print this help message and exit.
-f, --files         Show only files.
-d, --dirs          Show only directories.
-s <order>          Set the sort order. Acceptable options are:
                      'na': By name, ascending.
                      'nd': By name, descending.
                      'sa': By size, ascending.
                      'sd': By size, descending.
");
            exit(0);
        }

        while args.len() > next {
            if args[next] == "-s" {
                next += 1;
                if args.len() == next {
                    eprintln!("Missing a sorting type after argument #{}", next);
                    exit(1);
                }
                sort_choice = match args[next].as_str() {
                    "nd" => compare_name_des,
                    "sa" => compare_size_asc,
                    "sd" => compare_size_des,
                    _ => compare_name_asc
                };
            } else if args[next] == "-f" || args[next] == "--files" {
                filter = Filter::Files;
            } else if args[next] == "-d" || args[next] == "--dirs" {
                filter = Filter::Dirs;
            }
            next += 1;
        }
    }

    let res = fs::read_dir(".")
        .and_then(|v| v.fold(Ok(DirEntries::new(filter)), walk))
        .map(|mut entries| {
            entries.directories.sort_by(sort_choice);
            entries.files.sort_by(sort_choice);
            entries.others.sort_by(sort_choice);
            entries
        })
        .map(|entries| {
            // 20 = max # of digits in 64-bit integer
            entries.directories.iter().for_each(|entry: &Entry| {
                println!("{:>20}   \x1b[94m{}\x1b[0m", "", entry);
            });
            entries.files.iter().for_each(|entry| {
                println!("{:>20}   {}", entry.len, entry);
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
