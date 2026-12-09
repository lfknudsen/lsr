use chrono::{DateTime, Local};
use humanize_bytes::{self, humanize_bytes_decimal};
use std::{
    cmp::{Ordering, max},
    fmt,
    fs::{self, DirEntry},
    io::{self, Error, IsTerminal, Write},
    print,
    process::exit,
    time::SystemTime,
};

type Comp = fn(&Entry, &Entry) -> Ordering;

const TIME_FMT: &str = "%Y-%m-%d %H:%M";
const TIME_FMT_LENGTH: usize = 16;

type EntrySize = u128;

fn format_bytes(sz: EntrySize) -> String {
    let s = humanize_bytes_decimal!(sz);
    if s.ends_with(" B") {
        return s.replacen(" B", "  B", 1);
    }
    return s.to_string();
}

struct Entry {
    name: String,
    normalised_name: String,
    len: EntrySize,
    size_string: String,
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
                let len = metadata.len().into();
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
            normalised_name: name.to_lowercase(),
            len: len,
            size_string: format_bytes(len),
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
    let order = a.normalised_name.cmp(&b.normalised_name);
    if order == Ordering::Equal {
        a.name.cmp(&b.name)
    } else {
        order
    }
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

fn count_digits(mut num: EntrySize) -> usize {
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
    recursive: bool,
}

impl DirEntries {
    fn new(filter: Filter, recursive: bool) -> DirEntries {
        return DirEntries {
            files: Vec::new(),
            directories: Vec::new(),
            others: Vec::new(),
            max_size_width: 0,
            filter: filter,
            recursive: recursive,
        };
    }

    fn push(&mut self, item: &DirEntry) {
        let meta_result = item.file_type();
        match meta_result {
            Err(_) => (),
            Ok(t) => {
                let mut entry = Entry::new(item);
                if self.filter != Filter::Files && t.is_dir() && self.recursive {
                    entry.len += fs::read_dir(&item.path())
                        .and_then(|dir| dir.fold(Ok(0), rec_walk))
                        .map_or(0, |sz| sz);
                    entry.size_string = format_bytes(entry.len)
                }
                self.max_size_width = max(self.max_size_width, entry.size_string.len());
                if self.filter != Filter::Dirs && t.is_file() {
                    self.files.push(entry);
                } else if self.filter != Filter::Files && t.is_dir() {
                    self.directories.push(entry);
                } else if self.filter == Filter::All {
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

fn rec_walk(
    acc: Result<EntrySize, Error>,
    item: Result<DirEntry, Error>,
) -> Result<EntrySize, Error> {
    return acc.and_then(|mut total_size: EntrySize| {
        return item.map(|item| {
            let is_dir: bool = item.file_type().map_or(false, |t| t.is_dir());
            if is_dir {
                total_size += fs::read_dir(item.path())
                    .and_then(|v| v.fold(Ok(0), rec_walk))
                    .map_or(0, |sz| sz);
            } else {
                total_size += item.metadata().map_or(0, |metadata| metadata.len().into());
            }
            return total_size;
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
    let mut recursive: bool = false;
    let mut next = 0;
    if args.len() > 0 {
        if args[next] == "-h" || args[next] == "--help" {
            println!(
                "Usage: lsr [OPTIONS]
     
Options:
-h, --help          Print this help message and exit.
-f, --files         Show only files.
-d, --dirs          Show only directories.
-r                  Get the size of subdirectories as well.
-n                  Do not get the size of subdirectories.
-s <order>          Set the sort order. Acceptable options are:
                      'na': By name, ascending (default).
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
            } else if args[next] == "-r" {
                recursive = true;
            } else if args[next] == "-n" {
                recursive = false;
            } else {
                eprintln!("unrecognised argument '{}'", args[next]);
                exit(1);
            }
            next += 1;
        }
    }

    let pretty_print = std::io::stdout().is_terminal();
    if recursive && pretty_print {
        print!("Computing...");
        _ = io::stdout().flush();
    }
    let mut dir_colour = "\x1b[94m";
    let mut other_colour = "\x1b[95m";
    let mut reset = "\x1b[0m";
    if !pretty_print {
        dir_colour = "";
        other_colour = "";
        reset = "";
    }

    let res = fs::read_dir(".")
        .and_then(|v| v.fold(Ok(DirEntries::new(filter, recursive)), walk))
        .map(|mut entries| {
            entries.directories.sort_by(sort_choice);
            entries.files.sort_by(sort_choice);
            entries.others.sort_by(sort_choice);
            entries
        })
        .map(|entries| {
            if pretty_print {
                let (smaller, larger) = {
                    if entries.max_size_width <= "SIZE".len() {
                        (entries.max_size_width, "SIZE".len())
                    } else {
                        ("SIZE".len(), entries.max_size_width)
                    }
                };
                let padding = " ".repeat(larger - smaller);
                let header_size: &str = &(padding + "SIZE");
                const HEADER_MOD: &str = "MODIFIED";
                let mod_time_padding = " ".repeat(TIME_FMT_LENGTH - HEADER_MOD.len());
                const HEADER_NAME: &str = "NAME";
                const LINE: &str = "─";
                const BORDER_DELIM: &str = "─┬─";
                const HEADER_DELIM: &str = "   ";
                let header: String = format!(
                    "\x1b[1m{}{}{}{}{}{}\x1b[0m",
                    header_size,
                    HEADER_DELIM,
                    mod_time_padding,
                    HEADER_MOD,
                    HEADER_DELIM,
                    HEADER_NAME
                );
                println!(
                    "\r{}\n{}{}{}{}{}",
                    header,
                    LINE.repeat(header_size.len()),
                    BORDER_DELIM,
                    LINE.repeat(TIME_FMT_LENGTH),
                    BORDER_DELIM,
                    LINE.repeat(HEADER_NAME.len() * 4)
                );
            }
            const COLUMN: &str = " │ ";

            // 39 = max # of digits in 128-bit integer
            entries.directories.iter().for_each(|entry: &Entry| {
                let mod_time: DateTime<Local> = entry.modified_at.into();
                let size = match entries.recursive {
                    false => {
                        let output = " ".repeat(entries.max_size_width);
                        output
                    }
                    true => {
                        let string_version = &entry.size_string;
                        let (smaller, larger) = {
                            if entries.max_size_width <= string_version.len() {
                                (entries.max_size_width, string_version.len())
                            } else {
                                (string_version.len(), entries.max_size_width)
                            }
                        };
                        let padding = " ".repeat(larger - smaller);
                        let output = format!("{padding}{string_version}");
                        output
                    }
                };
                println!(
                    "{}{}{}{:<}{}{}{}",
                    size,
                    COLUMN,
                    mod_time.format(TIME_FMT),
                    COLUMN,
                    dir_colour,
                    entry,
                    reset,
                );
            });
            entries.files.iter().for_each(|entry| {
                let mod_time: DateTime<Local> = entry.modified_at.into();
                let size: String = {
                    let string_version = &entry.size_string;
                    let (smaller, larger) = {
                        if entries.max_size_width <= string_version.len() {
                            (entries.max_size_width, string_version.len())
                        } else {
                            (string_version.len(), entries.max_size_width)
                        }
                    };
                    let padding = " ".repeat(larger - smaller);
                    let output = format!("{padding}{string_version}");
                    output
                };

                println!(
                    "{}{}{}{}{:<}",
                    size,
                    COLUMN,
                    mod_time.format(TIME_FMT),
                    COLUMN,
                    entry,
                );
            });
            entries.others.iter().for_each(|entry| {
                let mod_time: DateTime<Local> = entry.modified_at.into();
                let size_string = match entry.len {
                    0 => " ".repeat(entries.max_size_width),
                    _ => {
                        let string_version = &entry.size_string;
                        let (smaller, larger) = {
                            if entries.max_size_width <= string_version.len() {
                                (entries.max_size_width, string_version.len())
                            } else {
                                (string_version.len(), entries.max_size_width)
                            }
                        };
                        let padding = " ".repeat(larger - smaller);
                        let output = format!("{padding}{string_version}");
                        output
                    }
                };
                println!(
                    "{}{}{}{:<}{}{}{}",
                    size_string,
                    COLUMN,
                    mod_time.format(TIME_FMT),
                    COLUMN,
                    other_colour,
                    entry,
                    reset,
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
