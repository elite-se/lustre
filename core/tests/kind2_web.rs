//! Tracks which examples of the Kind 2 web interface the toolchain accepts.
//!
//! `tests/corpus/kind2-web/STATUS.tsv` has one line per example: its name and
//! either `ok` or the first problem that `check` reports. After an intended
//! change, regenerate it and review the diff:
//!
//! ```sh
//! BLESS=1 cargo test -p lustre-core --test kind2_web
//! ```

use std::fs;
use std::path::{Path, PathBuf};

use lustre_core::{Options, Severity, analyze};

fn directory() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus/kind2-web")
}

fn status_of(path: &Path) -> String {
    let source = fs::read_to_string(path).expect("a readable example");
    let analysis = analyze(&source, &Options::default());
    let first_error = analysis
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.severity == Severity::Error);
    match first_error {
        None => "ok".to_owned(),
        Some(diagnostic) => {
            let (line, _) = diagnostic.primary.span.line_col(&source);
            format!("line {line}: [{}] {}", diagnostic.code, diagnostic.message)
        }
    }
}

#[test]
fn the_status_of_every_example_is_as_recorded() {
    let mut examples: Vec<PathBuf> = fs::read_dir(directory())
        .expect("the examples directory exists")
        .map(|entry| entry.expect("a readable directory entry").path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "lus"))
        .collect();
    examples.sort();
    assert_eq!(examples.len(), 40, "the web interface has 40 examples");

    let actual: String = examples
        .iter()
        .map(|path| {
            let name = path.file_stem().unwrap().to_string_lossy();
            format!("{name}\t{}\n", status_of(path))
        })
        .collect();

    let recorded = directory().join("STATUS.tsv");
    if std::env::var_os("BLESS").is_some() {
        fs::write(&recorded, &actual).expect("a writable status file");
        return;
    }
    let expected = fs::read_to_string(&recorded).unwrap_or_default();
    assert!(
        actual == expected,
        "the status of the examples changed. If that is intended, run with BLESS=1.\n\n{actual}"
    );
}
