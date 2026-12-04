use std::path::Path;
use std::process::{Command, Output};

fn lustre(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_lustre"))
        .args(args)
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data"))
        .output()
        .expect("the lustre binary runs")
}

#[test]
fn check_accepts_a_valid_file() {
    let output = lustre(&["check", "ok.lus"]);
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stderr.is_empty());
}

#[test]
fn check_reports_a_syntax_error_with_its_position() {
    let output = lustre(&["check", "broken.lus"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "broken.lus:4:1: error: missing ';' at 'tel'\n"
    );
}

#[test]
fn check_fails_on_a_missing_file() {
    let output = lustre(&["check", "no-such-file.lus"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).starts_with("error: cannot read"));
}
