//! `include`, read as Kind 2 reads it. The proofs run the `z3` binary, which
//! must be on `PATH`.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

fn data() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data"))
}

fn lustre(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_lustre"))
        .args(args)
        .current_dir(data())
        .output()
        .expect("the lustre binary runs")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn paths_are_read_from_the_including_file_and_each_file_once() {
    let output = lustre(&["prove", "include/main.lus", "--sequential"]);
    assert_eq!(text(&output.stderr), "");
    assert_eq!(
        text(&output.stdout),
        "valid      \"in range\" at include/main.lus:9:3 (0-inductive)\n\
         valid      \"never above\" at include/lib/clamp.lus:7:3 in main/clamp@254 (0-inductive)\n"
    );
    assert_eq!(output.status.code(), Some(0));
}

#[test]
fn include_dirs_are_searched_after_the_including_files_directory() {
    let output = lustre(&["check", "include/needs-dir.lus"]);
    let stderr = text(&output.stderr);
    assert!(
        stderr.contains("error[E0212]: cannot read `doubled.lus`"),
        "{stderr}"
    );
    assert!(
        stderr.contains("looked for `include/doubled.lus`"),
        "{stderr}"
    );
    assert_eq!(output.status.code(), Some(1));

    let output = lustre(&[
        "check",
        "include/needs-dir.lus",
        "--include-dir",
        "include/extra",
    ]);
    assert_eq!(text(&output.stderr), "");
    assert_eq!(output.status.code(), Some(0));
}

#[test]
fn a_file_that_includes_itself_declares_everything_twice() {
    let output = lustre(&["check", "include/itself.lus"]);
    let stderr = text(&output.stderr);
    assert!(
        stderr.contains("error[E0203]: node `main` is already declared"),
        "{stderr}"
    );
    assert_eq!(output.status.code(), Some(1));
}

/// Kind 2 never finds a file by an absolute path (kind2-caveats.md).
#[test]
fn an_absolute_path_names_the_file() {
    let library = data().join("include/lib/clamp.lus");
    let main = Path::new(env!("CARGO_TARGET_TMPDIR")).join("absolute-include.lus");
    fs::write(
        &main,
        format!(
            "include \"{}\"\n\nnode main(x: int) returns (y: int);\nlet\n  y = clamp(x);\ntel\n",
            library.display()
        ),
    )
    .expect("a writable temporary file");

    let output = lustre(&["check", &main.display().to_string()]);
    assert_eq!(text(&output.stderr), "");
    assert_eq!(output.status.code(), Some(0));
}

#[test]
fn json_places_name_their_file() {
    let output = lustre(&["check", "include/needs-dir.lus", "--format", "json"]);
    let report: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("the report is JSON");
    let place = &report["diagnostics"][0]["primary"]["place"];
    assert_eq!(place["file"], "include/needs-dir.lus");
    assert_eq!((&place["line"], &place["column"]), (&1.into(), &9.into()));
}
