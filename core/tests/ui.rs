//! Snapshot tests of rendered diagnostics, in the manner of rustc's UI tests.
//!
//! Each `tests/ui/NAME.lus` is checked, and what a user would see is compared
//! with `tests/ui/NAME.stderr`. A first line of the form
//! `-- features: NAME=on|off ...` sets feature flags for that file. Included
//! files are read from `tests/ui/include/`.
//!
//! After an intended change, regenerate the snapshots and review the diff:
//!
//! ```sh
//! BLESS=1 cargo test -p lustre-core --test ui
//! ```

use std::fs;
use std::path::{Path, PathBuf};

use lustre_core::{Included, Includes, Options, Sources, Style, analyze_files, explanations};

fn ui_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/ui")
}

fn sources() -> Vec<PathBuf> {
    let mut sources: Vec<PathBuf> = fs::read_dir(ui_dir())
        .expect("the ui directory exists")
        .map(|entry| entry.expect("a readable directory entry").path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "lus"))
        .collect();
    sources.sort();
    sources
}

fn options_for(source: &str) -> Options {
    let mut options = Options::default();
    let Some(settings) = source
        .lines()
        .next()
        .and_then(|line| line.strip_prefix("-- features:"))
    else {
        return options;
    };
    for setting in settings.split_whitespace() {
        let (name, value) = setting.split_once('=').expect("a NAME=on|off setting");
        options
            .set_feature(name, value == "on")
            .expect("a feature of the dialect");
    }
    options
}

/// Reads included files from `tests/ui/include/`, where they are not taken
/// for tests themselves.
struct UiIncludes;

impl Includes for UiIncludes {
    fn read(&self, _from: &str, path: &str) -> Result<Included, String> {
        let name = format!("include/{path}");
        let text =
            fs::read_to_string(ui_dir().join(&name)).map_err(|error| format!("{name}: {error}"))?;
        Ok(Included {
            key: name.clone(),
            name,
            text,
        })
    }
}

fn render(path: &Path) -> String {
    let source = fs::read_to_string(path).expect("a readable source file");
    let file = path.file_name().unwrap().to_string_lossy();
    let options = options_for(&source);
    let analysis = analyze_files(Sources::new(file, source), &UiIncludes, &options);
    let rendered: Vec<String> = analysis
        .diagnostics
        .iter()
        .map(|diagnostic| diagnostic.render_in(&analysis.sources, Style::Plain))
        .collect();
    // The renderer pads some lines; trailing spaces would only be noise in
    // the snapshots.
    let mut text = rendered
        .join("\n\n")
        .lines()
        .map(str::trim_end)
        .collect::<Vec<_>>()
        .join("\n");
    text.push('\n');
    text
}

#[test]
fn diagnostics_match_their_snapshots() {
    let bless = std::env::var_os("BLESS").is_some();
    let mut failures = Vec::new();

    for path in sources() {
        let actual = render(&path);
        let snapshot = path.with_extension("stderr");
        if bless {
            fs::write(&snapshot, &actual).expect("a writable snapshot");
            continue;
        }
        let expected = fs::read_to_string(&snapshot).unwrap_or_default();
        if actual != expected {
            failures.push(format!(
                "--- {} ---\nexpected:\n{expected}\nactual:\n{actual}",
                path.display()
            ));
        }
    }

    assert!(
        failures.is_empty(),
        "{} snapshot(s) differ. If the change is intended, run with BLESS=1.\n\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// PLAN.md, section 6: one small file per diagnostic code.
#[test]
fn every_code_has_a_snapshot() {
    let names: Vec<String> = sources()
        .iter()
        .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    for explanation in explanations() {
        let code = explanation.code.0;
        assert!(
            names.iter().any(|name| name.starts_with(code)),
            "no tests/ui file starts with {code}"
        );
    }
}

/// A snapshot that shows another code than its file name announces has
/// drifted.
#[test]
fn snapshots_show_the_code_they_are_named_after() {
    for path in sources() {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let Some(code) = explanations()
            .into_iter()
            .map(|explanation| explanation.code.0)
            .find(|code| name.starts_with(code))
        else {
            continue;
        };
        assert!(
            render(&path).contains(&format!("[{code}]")),
            "{name} does not produce {code}"
        );
    }
}
