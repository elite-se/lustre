use std::fs;
use std::path::Path;

use lustre_core::{Options, Style, check};

/// Every program in the corpus is valid, so `check` must stay silent on all of
/// them.
#[test]
fn corpus_checks_clean() {
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus");
    let mut checked = 0;
    for entry in fs::read_dir(&corpus).expect("the corpus directory exists") {
        let path = entry.expect("a readable directory entry").path();
        if path.extension().is_none_or(|extension| extension != "lus") {
            continue;
        }
        let source = fs::read_to_string(&path).expect("a readable corpus file");
        let rendered: Vec<String> = check(&source, &Options::default())
            .iter()
            .map(|d| d.render(&path.display().to_string(), &source, Style::Plain))
            .collect();
        assert!(rendered.is_empty(), "{}", rendered.join("\n"));
        checked += 1;
    }
    assert!(checked > 0, "no .lus files in {}", corpus.display());
}
