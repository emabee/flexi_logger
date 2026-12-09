#!/usr/bin/env run-cargo-script
//! ```cargo
//! [dependencies]
//! yansi = "1.0"
//! ```
extern crate yansi;
use std::process::Command;

macro_rules! run_command {
    ($cmd:expr) => {
        let mut command = command!($cmd);
        let mut child = command.spawn().unwrap();
        let status = child.wait().unwrap();
        if !status.success() {
            println!(
                "{} in {}",
                yansi::Paint::red("qualify terminates due to error"),
                yansi::Paint::yellow($cmd)
            );
            std::process::exit(-1);
        }
    };
}

macro_rules! command {
    ($cmd:expr) => {{
        print!("\n> {}\n", yansi::Paint::yellow($cmd));
        let mut chips = $cmd.split(' ');
        let mut command = Command::new(chips.next().unwrap());
        for chip in chips {
            command.arg(chip);
        }
        command
    }};
}

fn run_script(s: &str) {
    let mut path = std::path::PathBuf::from("./scripts");
    path.push(s);
    let command = format!(
        "cargo script {}",
        path.to_string_lossy().to_owned().to_string()
    );
    run_command!(&command);
}

fn main() {
    let mut run_tests = true;

    for arg in std::env::args() {
        if &arg == "--no-test" {
            run_tests = false;
        }
    }

    println!("Qualify flexi_logger");
    run_command!("date");

    // format
    run_command!("cargo fmt --check");

    // Build in important variants
    std::fs::remove_file("Cargo.lock").ok();
    run_command!("cargo +1.91.0 build --no-default-features");
    run_command!("cargo +1.91.0 build --all-features");

    std::fs::remove_file("Cargo.lock").ok();
    run_command!("cargo build");
    run_command!("cargo build --no-default-features");
    run_command!("cargo build --all-features");
    run_command!("cargo build --release");
    run_command!("cargo build --release --all-features");

    // Clippy in important variants
    run_command!("cargo clippy -- -D warnings");
    run_command!("cargo clippy --all-features -- -D warnings");
    run_command!("cargo +nightly clippy --all-targets --all-features -- -D warnings");

    // doc
    run_command!("cargo +nightly doc --all-features --no-deps --open");

    if run_tests {
        run_command!("cargo +nightly test --all-features --doc");

        // Run tests in important variants
        run_command!("cargo +1.91.0 test --all-features");
        run_command!("cargo test --release --all-features");
        run_command!("cargo test --no-default-features");
        run_command!("cargo test --release");
        run_command!("cargo test --release --features specfile_without_notification");
    }
    // check version consistency
    run_command!("cargo run --example version_numbers");

    // error out on semver violations
    run_command!("cargo semver-checks");

    if run_tests {
        // check git status
        let mut cmd = command!("git status -s");
        let child = cmd.stdout(std::process::Stdio::piped()).spawn().unwrap();
        let output = child.wait_with_output().unwrap();
        if output.stdout.len() > 0 {
            print!("> {}", yansi::Paint::red("there are unsubmitted files"));
            std::process::exit(-1);
        }
        // say goodbye
        println!(
            "\n\
        > all done :-)  Looks like you're ready to\n\
        - \"git push\"\n\
        - check if the github actions were successful, and then\n\
        - \"cargo publish\""
        );

        // cleanup
        run_script("cleanup");
    }
}
