//! `include`: reads the named files into the program, as Kind 2 does.
//!
//! Each `include` is replaced by the declarations of its file, in place, and
//! the file's own includes are read the same way. A file is read once: a
//! later `include` of it adds nothing, which also ends cycles. The first file
//! does not count as read, so a file that includes itself declares everything
//! twice; Kind 2 behaves the same.

use std::collections::HashSet;

use crate::{Diagnostic, Dialect, Sources, ast, codes};

/// Reads the files that `include` names. This crate does no I/O; the host
/// implements it: the CLI from the file system, the web app from its programs.
pub trait Includes {
    /// The file that `include "path"` names, written in the file named `from`.
    /// The error says why it cannot be read.
    fn read(&self, from: &str, path: &str) -> Result<Included, String>;
}

/// A file read for an `include`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Included {
    /// Equal for two paths that lead to the same file, and only then.
    pub key: String,
    /// The name shown in messages, and passed back as `from` for the
    /// includes of this file.
    pub name: String,
    pub text: String,
}

/// For a program given as one text: no other file can be read.
pub struct NoIncludes;

impl Includes for NoIncludes {
    fn read(&self, _from: &str, _path: &str) -> Result<Included, String> {
        Err("the program is given as one text, so no other file can be read".to_owned())
    }
}

/// Parses the first file of `sources` and every file it includes, which are
/// added to `sources`.
pub(crate) fn read_program(
    sources: &mut Sources,
    includes: &dyn Includes,
    dialect: Dialect,
    diagnostics: &mut Vec<Diagnostic>,
) -> ast::Program {
    let mut reader = Reader {
        sources,
        includes,
        dialect,
        diagnostics,
        read: HashSet::new(),
    };
    ast::Program {
        declarations: reader.file(0),
        constraints: Vec::new(),
    }
}

struct Reader<'a> {
    sources: &'a mut Sources,
    includes: &'a dyn Includes,
    dialect: Dialect,
    diagnostics: &'a mut Vec<Diagnostic>,
    /// The keys of the files read so far for an `include`.
    read: HashSet<String>,
}

impl Reader<'_> {
    fn file(&mut self, file: usize) -> Vec<ast::Declaration> {
        let parsed = lustre_parser::parse_file(self.sources, file, self.dialect);
        self.diagnostics.extend(parsed.diagnostics);
        let from = self.sources.files()[file].name.clone();

        let mut declarations = Vec::new();
        for declaration in parsed.program.declarations {
            let ast::Declaration::Include(include) = declaration else {
                declarations.push(declaration);
                continue;
            };
            match self.includes.read(&from, &include.path) {
                Ok(included) => {
                    if self.read.insert(included.key) {
                        let file = self.sources.add(included.name, &included.text);
                        declarations.extend(self.file(file));
                    }
                }
                Err(reason) => self.diagnostics.push(
                    Diagnostic::error(
                        codes::INCLUDE_NOT_FOUND,
                        format!("cannot read `{}`", include.path),
                        include.path_span,
                    )
                    .label("not found")
                    .note(reason),
                ),
            }
        }
        declarations
    }
}
