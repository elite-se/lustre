//! The files of a program, in one space of offsets.
//!
//! An `include` brings in other files. Their texts are laid end to end, each
//! after a line break, so that a [`Span`] says by its offsets alone which
//! file it is in. Spans index the joined text; [`Sources::locate`] turns an
//! offset into a file, a line and a column.

use crate::span::Span;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sources {
    text: String,
    files: Vec<SourceFile>,
}

/// One file, and where its text lies in the joined text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceFile {
    /// The name shown in messages.
    pub name: String,
    pub start: usize,
    pub end: usize,
}

/// Where an offset is, for people.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Location<'a> {
    pub file: &'a str,
    /// One-based.
    pub line: usize,
    /// One-based, in characters.
    pub column: usize,
}

impl Sources {
    /// A program of one file, so far.
    pub fn new(name: impl Into<String>, text: impl Into<String>) -> Self {
        let text = text.into();
        Sources {
            files: vec![SourceFile {
                name: name.into(),
                start: 0,
                end: text.len(),
            }],
            text,
        }
    }

    /// Adds a file after the others and returns its index.
    pub fn add(&mut self, name: impl Into<String>, text: &str) -> usize {
        // The line break keeps the end of one file apart from the start of the
        // next: an empty span at either is in the right file.
        self.text.push('\n');
        let start = self.text.len();
        self.text.push_str(text);
        self.files.push(SourceFile {
            name: name.into(),
            start,
            end: self.text.len(),
        });
        self.files.len() - 1
    }

    /// The texts of all files, joined. Spans index it.
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn files(&self) -> &[SourceFile] {
        &self.files
    }

    /// The text of one file.
    pub fn file_text(&self, file: &SourceFile) -> &str {
        &self.text[file.start..file.end]
    }

    /// The file that `offset` is in.
    pub fn file_at(&self, offset: usize) -> &SourceFile {
        let after = self.files.partition_point(|file| file.start <= offset);
        &self.files[after.saturating_sub(1)]
    }

    /// The file, line and column of the start of `span`.
    pub fn locate(&self, span: Span) -> Location<'_> {
        let file = self.file_at(span.start);
        let local = Span::new(span.start - file.start, span.start - file.start);
        let (line, column) = local.line_col(self.file_text(file));
        Location {
            file: &file.name,
            line,
            column,
        }
    }
}

impl std::fmt::Display for Location<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:{}:{}", self.file, self.line, self.column)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_offset_is_located_in_its_own_file() {
        let mut sources = Sources::new("main.lus", "a\nbc");
        let lib = sources.add("lib.lus", "de\nf");
        let lib = &sources.files()[lib];
        assert_eq!(sources.file_text(lib), "de\nf");

        let at = |offset| sources.locate(Span::new(offset, offset)).to_string();
        assert_eq!(at(3), "main.lus:2:2");
        // The end of the first file is still in it.
        assert_eq!(at(4), "main.lus:2:3");
        assert_eq!(at(lib.start), "lib.lus:1:1");
        assert_eq!(at(lib.start + 3), "lib.lus:2:1");
        assert_eq!(at(lib.end), "lib.lus:2:2");
    }
}
