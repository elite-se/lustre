use std::path::Path;
use std::process::{Command, Output};

fn lustre(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_lustre"))
        .args(args)
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data"))
        .output()
        .expect("the lustre binary runs")
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn check_accepts_a_valid_file() {
    let output = lustre(&["check", "ok.lus"]);
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stderr.is_empty());
}

#[test]
fn check_renders_a_syntax_error_without_colour_when_piped() {
    let output = lustre(&["check", "broken.lus"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output),
        "\
error[E0002]: expected `;`, found `tel`
 --> broken.lus:3:8
  |
3 |   y = x
  |        ^ expected `;`
4 | tel
  | --- unexpected token
  |
help: add `;`
  |
3 |   y = x;
  |        +

broken.lus: 1 error
"
    );
}

#[test]
fn check_fails_on_a_missing_file() {
    let output = lustre(&["check", "no-such-file.lus"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).starts_with("error: cannot read"));
}

/// Kind 2 verifies a node without inputs like any other, so it needs no flag
/// and gets no warning.
#[test]
fn a_node_without_inputs_is_accepted() {
    let output = lustre(&["check", "no-inputs.lus"]);
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stderr.is_empty());
}

#[test]
fn a_feature_of_the_dialect_can_be_switched_on() {
    let output = lustre(&["check", "fby.lus"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).starts_with("error[E0102]: the `fby` operator is not available"));

    let output = lustre(&["check", "fby.lus", "--feature", "fby=on"]);
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stderr.is_empty());
}

#[test]
fn an_unknown_feature_names_the_known_ones() {
    let output = lustre(&["check", "ok.lus", "--feature", "no-such-feature=on"]);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        stderr(&output),
        "error: dialect `kind2` has no feature `no-such-feature`; \
         its features are: fby, slicing, duplicate-fields, state-in-function-bounds, \
         subrange-candidates\n"
    );
}

#[test]
fn explain_prints_the_long_form_of_a_code() {
    let output = lustre(&["explain", "e0102"]);
    assert_eq!(output.status.code(), Some(0));
    assert!(stdout(&output).starts_with("E0102: the `fby` operator"));
}

#[test]
fn explain_without_a_code_lists_all_codes() {
    let output = lustre(&["explain"]);
    assert_eq!(output.status.code(), Some(0));
    let listed: Vec<String> = stdout(&output)
        .lines()
        .map(|line| {
            line.split_whitespace()
                .next()
                .unwrap_or_default()
                .to_owned()
        })
        .collect();
    // Codes from every stage, in order.
    for code in ["E0001", "E0102", "E0201", "W0201"] {
        assert!(
            listed.iter().any(|listed| listed == code),
            "{code} is missing"
        );
    }
    assert!(listed.is_sorted(), "{listed:?}");
}

#[test]
fn explain_rejects_an_unknown_code() {
    let output = lustre(&["explain", "E9999"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("is not a diagnostic code"));
}

#[test]
fn check_can_report_in_json() {
    let output = lustre(&["check", "broken.lus", "--format", "json"]);
    assert_eq!(output.status.code(), Some(1));
    // Nothing for people on stderr; everything on stdout.
    assert!(output.stderr.is_empty());
    let report: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("the output is JSON");
    assert_eq!(report["file"], "broken.lus");
    let diagnostic = &report["diagnostics"][0];
    assert_eq!(diagnostic["code"], "E0002");
    assert_eq!(diagnostic["severity"], "error");
    assert_eq!(diagnostic["message"], "expected `;`, found `tel`");
    assert_eq!(diagnostic["primary"]["place"]["line"], 3);
    assert_eq!(diagnostic["primary"]["place"]["column"], 8);
    assert_eq!(diagnostic["fixes"][0]["edits"][0]["replacement"], ";");
    assert!(
        diagnostic["rendered"]
            .as_str()
            .unwrap()
            .starts_with("error[E0002]")
    );
}
