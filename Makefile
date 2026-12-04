all: src/main.rs
	cargo build -r; cd target/release; install lsr.exe
