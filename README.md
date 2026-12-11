# LSR

List the contents of the current directory. Can optionally compute the size of subdirectories.\
Can sort by name, size, modification time, and creation time in ascending and descending order.

Size can be shown as raw bytes, SI units (kB, mB, etc.), or IEC units (KiB, MiB, etc.).\
The programme defaults to SI units on all platforms other than Windows.

![img](example.png)

Header rows and name colours are not passed on if used in a pipeline:

![pipeline screenshot](example_pipeline.png)

## Setup

If you are on Windows and have my [install](https://github.com/lfknudsen/install)
programme, you can use the included Makefile to compile and install the app:

```
make
```

Otherwise, you will have to do so manually:
First execute the following command:
```
cargo build -r
```

Then move the output binary file in `target/release` to a location on your PATH.

## Usage

```
Usage: lsr [OPTIONS]

Options:
-h, --help                      Print this help message and exit.
-f, --files                     Show only files.
-d, --dirs                      Show only directories.
-r, --recurse, --recursive      Get the size of subdirectories as well.
-n, --names                     Only print names.
-b, --bytes                     Display the size in bytes instead of being human-readable.
-i, --iec, --1024               Display sizes in IEC units (1024 bytes per kilobyte).
                                Defaults to true if run on Windows.
--1000                          Display sizes in SI units (1000 bytes per kilobyte).
                                Defaults to true if run on non-Windows.
-s <order>                      Set the sort order. Acceptable options are:
                                  'na': By name, ascending (default).
                                  'nd': By name, descending.
                                  'sa': By size, ascending.
                                  'sd': By size, descending.
                                  'ma': By last modification time, ascending.
                                  'md': By last modification time, descending.
                                  'ca': By creation time, ascending.
                                  'cd': By creation time, descending.
```


## See also
[gaze](https://github.com/lfknudsen/gaze): A directory listing of just video files,
displaying bit-rate, fps, size, and resolution.\
[lsc](https://github.com/lfknudsen/lsc): A similar programme written in C++.\
[lsf](https://github.com/lfknudsen/lsf): A similar programme written in F#.
