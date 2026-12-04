use chrono::{DateTime, Local};
use std::{
    cmp::{Ordering, max},
    fmt,
    fs::{self, DirEntry},
    io::Error,
    process::exit,
    time::SystemTime,
};

type Comp = fn(&Entry, &Entry) -> Ordering;

const TIME_FMT: &str = "%Y-%m-%d %T";

struct Entry {
    name: String,
    len: u64,
    modified_at: SystemTime,
    created_at: SystemTime,
}

impl Entry {
    fn new(dir_entry: &DirEntry) -> Entry {
        let filename = dir_entry.file_name();
        let name = filename.to_str().unwrap_or("Unknown name");
        let fallback_sys_time = SystemTime::UNIX_EPOCH;
        let (len, modified_at, created_at) = match dir_entry.metadata() {
            Err(_) => (0, fallback_sys_time, fallback_sys_time),
            Ok(metadata) => {
                let len = metadata.len();
                let modified_at = metadata
                    .modified()
                    .map_or(fallback_sys_time, |sys_time| sys_time);
                let created_at = metadata
                    .created()
                    .map_or(fallback_sys_time, |sys_time| sys_time);
                (len, modified_at, created_at)
            }
        };
        return Entry {
            name: String::from(name),
            len: len,
            modified_at: modified_at,
            created_at: created_at,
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

fn compare_mod_time_asc(a: &Entry, b: &Entry) -> Ordering {
    a.modified_at.cmp(&b.modified_at)
}

fn compare_mod_time_des(a: &Entry, b: &Entry) -> Ordering {
    compare_mod_time_asc(b, a)
}

fn compare_create_time_asc(a: &Entry, b: &Entry) -> Ordering {
    a.created_at.cmp(&b.created_at)
}

fn compare_create_time_des(a: &Entry, b: &Entry) -> Ordering {
    compare_create_time_asc(b, a)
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
            files: Vec::new(),
            directories: Vec::new(),
            others: Vec::new(),
            max_size_width: 0,
            filter: filter,
        };
    }

    fn push(&mut self, item: &DirEntry) {
        let meta_result = item.file_type();
        match meta_result {
            Err(_) => (),
            Ok(t) => {
                if self.filter != Filter::Dirs && t.is_file() {
                    let entry = Entry::new(item);
                    self.max_size_width = max(self.max_size_width, count_digits(entry.len));
                    self.files.push(entry);
                } else if self.filter != Filter::Files && t.is_dir() {
                    let entry = Entry::new(item);
                    self.max_size_width = max(self.max_size_width, count_digits(entry.len));
                    self.directories.push(entry);
                } else if self.filter == Filter::All {
                    let entry = Entry::new(item);
                    self.max_size_width = max(self.max_size_width, count_digits(entry.len));
                    self.others.push(entry);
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
    let mut sort_choice: Comp = compare_name_asc;
    let mut filter: Filter = Filter::All;
    let mut next = 0;
    if args.len() > 0 {
        if args[next] == "-h" || args[next] == "--help" {
            println!(
                "Usage: lsr [OPTIONS]
     
Options:
-h, --help          Print this help message and exit.
-f, --files         Show only files.
-d, --dirs          Show only directories.
-s <order>          Set the sort order. Acceptable options are:
                      'na': By name, ascending.
                      'nd': By name, descending.
                      'sa': By size, ascending.
                      'sd': By size, descending.
                      'ma': By last modification time, ascending.
                      'md': By last modification time, descending.
                      'ca': By creation time, ascending.
                      'cd': By creation time, descending.
"
            );
            exit(0);
        }

        while args.len() > next {
            if args[next] == "-s" {
                next += 1;
                if args.len() == next {
                    eprintln!("missing a sorting type after argument #{}", next);
                    exit(1);
                }
                sort_choice = match args[next].as_str() {
                    "nd" => compare_name_des,
                    "sa" => compare_size_asc,
                    "sd" => compare_size_des,
                    "ma" => compare_mod_time_asc,
                    "md" => compare_mod_time_des,
                    "ca" => compare_create_time_asc,
                    "cd" => compare_create_time_des,
                    _ => compare_name_asc,
                };
            } else if args[next] == "-f" || args[next] == "--files" {
                filter = Filter::Files;
            } else if args[next] == "-d" || args[next] == "--dirs" {
                filter = Filter::Dirs;
            } else {
                eprintln!("unrecognised argument '{}'", args[next]);
                exit(1);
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
            const HEADER_SIZE: &str = "                SIZE";
            const HEADER_MOD: &str = "           MODIFIED";
            const HEADER_NAME: &str = "NAME";
            const LINE: &str = "─";
            const BORDER_DELIM: &str = "─┬─";
            const HEADER_DELIM: &str = "   ";
            let header: String = format!(
                "\x1b[1m{}{}{}{}{}\x1b[0m",
                HEADER_SIZE, HEADER_DELIM, HEADER_MOD, HEADER_DELIM, HEADER_NAME
            );
            println!(
                "{}\n{}{}{}{}{}",
                header,
                LINE.repeat(HEADER_SIZE.len()),
                BORDER_DELIM,
                LINE.repeat(HEADER_MOD.len()),
                BORDER_DELIM,
                LINE.repeat(HEADER_NAME.len() * 4)
            );
            const COLUMN: &str = " │ ";

            // 20 = max # of digits in 64-bit integer
            entries.directories.iter().for_each(|entry: &Entry| {
                let mod_time: DateTime<Local> = entry.modified_at.into();
                println!(
                    "{:>20}{}{}{}\x1b[94m{}\x1b[0m",
                    "",
                    COLUMN,
                    mod_time.format(TIME_FMT),
                    COLUMN,
                    entry,
                );
            });
            entries.files.iter().for_each(|entry| {
                let mod_time: DateTime<Local> = entry.modified_at.into();
                println!(
                    "{:>20}{}{}{}{}",
                    entry.len,
                    COLUMN,
                    mod_time.format(TIME_FMT),
                    COLUMN,
                    entry,
                );
            });
            entries.others.iter().for_each(|entry| {
                let mod_time: DateTime<Local> = entry.modified_at.into();
                println!(
                    "{:>20}{}{}{}\x1b[95m{}\x1b[0m",
                    "",
                    COLUMN,
                    mod_time.format(TIME_FMT),
                    COLUMN,
                    entry,
                );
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
