use chrono::{DateTime, Local};
use humanize_bytes::{self, humanize_bytes_binary, humanize_bytes_decimal};
use std::{
    cmp::{Ordering, max},
    fmt,
    fs::{self, DirEntry},
    io::{self, Error, IsTerminal, Write},
    print,
    process::exit,
    time::SystemTime,
};

const HELP_TEXT: &str = "Usage: lsr [OPTIONS]
     
Options:
-h, --help                      Print this help message and exit.
-f, --files                     Show only files.
-d, --dirs                      Show only directories.
-r, --recurse, --recursive      Get the size of subdirectories as well.
-n, --names                     Print only names.
-b, --bytes                     Display the size in bytes instead of being human-readable.
-i, --iec, --1024               Display sizes in IEC units (1024 bytes per kilobyte).
                                    Defaults to true if run on Windows.
--si, --1000                    Display sizes in SI units (1000 bytes per kilobyte).
                                    Defaults to true if run on non-Windows.
-s, --sort <order>              Set the sort order. Acceptable options are:
                                  'na': By name, ascending (default).
                                  'nd': By name, descending.
                                  'sa': By size, ascending.
                                  'sd': By size, descending.
                                  'ma': By last modification time, ascending.
                                  'md': By last modification time, descending.
                                  'ca': By creation time, ascending.
                                  'cd': By creation time, descending.
";

type Comp = fn(&Entry, &Entry) -> Ordering;

const TIME_FMT: &str = "%Y-%m-%d %H:%M";
const TIME_FMT_LENGTH: usize = 16;

type EntrySize = u128;

fn format_bytes(sz: EntrySize, show_raw_bytes: bool, iec_units: bool) -> String {
    if show_raw_bytes {
        return format!("{sz}");
    }
    if iec_units {
        let s = humanize_bytes_binary!(sz);
        if s.ends_with(" B") {
            return s.replacen(" B", "   B", 1);
        }
        return s.to_string();
    } else {
        let s = humanize_bytes_decimal!(sz);
        if s.ends_with(" B") {
            return s.replacen(" B", "  B", 1);
        }
        return s.to_string();
    };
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
    fn new(dir_entry: &DirEntry, show_raw_bytes: bool, iec_units: bool) -> Entry {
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
            size_string: format_bytes(len, show_raw_bytes, iec_units),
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

struct DirEntries {
    max_size_width: usize,
    filter: Filter,
    recursive: bool,
    show_raw_byte_size: bool,
    iec_units: bool,
    only_names: bool,
    files: Vec<Entry>,
    directories: Vec<Entry>,
    others: Vec<Entry>,
}

impl DirEntries {
    fn new(
        filter: Filter,
        recursive: bool,
        show_raw_size: bool,
        iec_units: bool,
        only_names: bool,
    ) -> DirEntries {
        return DirEntries {
            files: Vec::new(),
            directories: Vec::new(),
            others: Vec::new(),
            max_size_width: 0,
            filter: filter,
            recursive: recursive,
            show_raw_byte_size: show_raw_size,
            iec_units: iec_units,
            only_names: only_names,
        };
    }

    fn push(&mut self, item: &DirEntry) {
        let meta_result = item.file_type();
        match meta_result {
            Err(_) => (),
            Ok(t) => {
                let mut entry = Entry::new(item, self.show_raw_byte_size, self.iec_units);
                if self.filter != Filter::Files && t.is_dir() && self.recursive {
                    entry.len += fs::read_dir(&item.path())
                        .and_then(|dir| dir.fold(Ok(0), rec_walk))
                        .map_or(0, |sz| sz);
                    entry.size_string =
                        format_bytes(entry.len, self.show_raw_byte_size, self.iec_units);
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
    let mut show_raw_size: bool = false;
    let mut iec_units: bool = std::env::consts::OS == "windows";
    let mut only_names = false;

    let mut next = 0;
    while next < args.len() {
        let arg = args[next].chars().collect::<Vec<char>>();
        if arg.len() < 2 || arg[0] != '-' {
            eprintln!("unrecognised argument '{}'", args[next]);
            exit(1);
        }

        if arg[1] == '-' {
            match args[next].as_str() {
                "--help" => {
                    print!("{HELP_TEXT}");
                    exit(0);
                }
                "--files" => filter = Filter::Files,
                "--dirs" => filter = Filter::Dirs,
                "--recurse" | "--recursive" => recursive = true,
                "--names" => only_names = true,
                "--bytes" => show_raw_size = true,
                "--1024" | "--iec" => iec_units = true,
                "--si" | "--1000" => iec_units = false,
                "--sort" => {
                    next += 1;
                    if args.len() == next {
                        eprint!("missing a sorting type after argument #{}", next);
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
                }
                _ => {
                    eprintln!("unrecognised argument '{}'", args[next]);
                    exit(1);
                }
            }
        } else {
            let mut n = 1;
            while n < arg.len() {
                match arg[n] {
                    'h' => {
                        print!("{HELP_TEXT}");
                        exit(0);
                    }
                    'f' => filter = Filter::Files,
                    'd' => filter = Filter::Dirs,
                    'r' => recursive = true,
                    'n' => only_names = true,
                    'b' => show_raw_size = true,
                    'i' => iec_units = true,
                    's' => {
                        next += 1;
                        if args.len() == next {
                            eprint!("missing a sorting type after argument #{}", next);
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
                    }
                    _ => {
                        eprintln!("unrecognised argument '{}'", args[next]);
                        exit(1);
                    }
                }
                n += 1;
            }
        }
        next += 1;
    }

    let state = DirEntries::new(filter, recursive, show_raw_size, iec_units, only_names);

    let pretty_print = std::io::stdout().is_terminal();
    if state.recursive && pretty_print {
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
        .and_then(|v| v.fold(Ok(state), walk))
        .map(|mut entries| {
            entries.directories.sort_by(sort_choice);
            entries.files.sort_by(sort_choice);
            entries.others.sort_by(sort_choice);
            entries
        })
        .map(|entries| {
            let mut out = io::stdout().lock();
            if entries.only_names {
                if entries.recursive && pretty_print {
                    _ = write!(out, "\r                    \r");
                }
                entries.directories.iter().for_each(|entry: &Entry| {
                    _ = write!(out, "{dir_colour}{entry}{reset}");
                });
                entries.files.iter().for_each(|entry: &Entry| {
                    _ = writeln!(out, "{entry}");
                });
                entries.others.iter().for_each(|entry: &Entry| {
                    _ = writeln!(out, "{other_colour}{entry}{reset}");
                });
                exit(0);
            }

            if pretty_print {
                if entries.directories.len() == 0
                    && entries.files.len() == 0
                    && entries.others.len() == 0
                {
                    _ = writeln!(out, "Directory is empty.");
                    exit(0);
                }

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
                _ = writeln!(
                    out,
                    "\r{header}\n{}{BORDER_DELIM}{}{BORDER_DELIM}{}",
                    LINE.repeat(header_size.len()),
                    LINE.repeat(TIME_FMT_LENGTH),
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
                        let (smaller, larger) = {
                            if entries.max_size_width <= entry.size_string.len() {
                                (entries.max_size_width, entry.size_string.len())
                            } else {
                                (entry.size_string.len(), entries.max_size_width)
                            }
                        };
                        let padding = " ".repeat(larger - smaller);
                        let output = format!("{padding}{}", entry.size_string);
                        output
                    }
                };
                _ = writeln!(
                    out,
                    "{size}{COLUMN}{}{COLUMN}{dir_colour}{entry}{reset}",
                    mod_time.format(TIME_FMT),
                );
            });
            entries.files.iter().for_each(|entry| {
                let mod_time: DateTime<Local> = entry.modified_at.into();
                let size: String = {
                    let (smaller, larger) = {
                        if entries.max_size_width <= entry.size_string.len() {
                            (entries.max_size_width, entry.size_string.len())
                        } else {
                            (entry.size_string.len(), entries.max_size_width)
                        }
                    };
                    let padding = " ".repeat(larger - smaller);
                    let output = format!("{padding}{}", entry.size_string);
                    output
                };

                _ = writeln!(
                    out,
                    "{size}{COLUMN}{}{COLUMN}{entry}",
                    mod_time.format(TIME_FMT),
                );
            });
            entries.others.iter().for_each(|entry| {
                let mod_time: DateTime<Local> = entry.modified_at.into();
                let size_string = match entry.len {
                    0 => " ".repeat(entries.max_size_width),
                    _ => {
                        let (smaller, larger) = {
                            if entries.max_size_width <= entry.size_string.len() {
                                (entries.max_size_width, entry.size_string.len())
                            } else {
                                (entry.size_string.len(), entries.max_size_width)
                            }
                        };
                        let padding = " ".repeat(larger - smaller);
                        let output = format!("{padding}{}", entry.size_string);
                        output
                    }
                };
                _ = writeln!(
                    out,
                    "{size_string}{COLUMN}{}{COLUMN}{other_colour}{entry}{reset}",
                    mod_time.format(TIME_FMT),
                );
            });
        });
    match res {
        Err(v) => {
            eprintln!("{v}");
            exit(1);
        }
        _ => (),
    };
}
