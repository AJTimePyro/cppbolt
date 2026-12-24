//! Source identity and location primitives shared by every stage.

use std::fmt;

/// Unique identifier for an open or included source file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FileId(pub u32);

/// Represents a source code span with file, line, column, and length.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Span {
    /// Originating file ID.
    pub file: FileId,
    /// 1-based line number.
    pub line: u32,
    /// 1-based column number.
    pub col: u32,
    /// Length of the span in UTF-8 bytes.
    pub len: u32,
}

impl Span {
    /// Constructs a span with the specified boundaries.
    pub const fn new(file: FileId, line: u32, col: u32, len: u32) -> Self {
        Self {
            file,
            line,
            col,
            len,
        }
    }

    /// Constructs a 1-character point span.
    pub const fn point(file: FileId, line: u32, col: u32) -> Self {
        Self::new(file, line, col, 1)
    }
}

impl fmt::Display for FileId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "file{}", self.0)
    }
}

/// Where an include file was found in the search order.
///
/// Used by `#include_next` and `__has_include_next` to resume searching
/// strictly after the directory that provided the current file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IncludeOrigin {
    /// Resolved from the built-in embedded header table.
    Embedded,
    /// Resolved relative to the including file's directory (for quoted includes).
    QuotedParent,
    /// Resolved from an `-I` include directory at the given index.
    IncludeDir(usize),
    /// Resolved relative to the process working directory.
    Cwd,
}

/// Supplies non-embedded include files.
///
/// The core never touches the filesystem; the native CLI installs a provider
/// and browser/Node callers simply leave it unset.
pub trait IncludeProvider {
    /// Reads an include file by path, returning its contents if found.
    fn read_include(&self, name: &str) -> Option<String>;

    /// Resolves an include directive and returns its canonical name together
    /// with its contents.
    ///
    /// `including_file` is the resolved name of the file containing the
    /// directive and `quoted` distinguishes `"..."` from `<...>`. The returned
    /// name is used for diagnostics, `#pragma once`, and cycle detection.
    /// Providers that only look names up globally can keep the default.
    fn resolve_include(
        &self,
        name: &str,
        _including_file: Option<&str>,
        _quoted: bool,
    ) -> Option<ResolvedInclude> {
        let content = self.read_include(name)?;
        Some(ResolvedInclude {
            name: name.to_string(),
            content,
        })
    }

    /// Resolves an include directive, returning both the resolved include and
    /// where in the search order it was found.
    ///
    /// Providers that do not distinguish search directories can keep the
    /// default implementation, which delegates to [`Self::resolve_include`].
    fn resolve_include_with_origin(
        &self,
        name: &str,
        including_file: Option<&str>,
        quoted: bool,
    ) -> Option<(ResolvedInclude, IncludeOrigin)> {
        self.resolve_include(name, including_file, quoted)
            .map(|resolved| (resolved, IncludeOrigin::Cwd))
    }

    /// Resolves an `#include_next` or `__has_include_next` lookup, resuming
    /// strictly after `after_origin`.
    ///
    /// Providers that do not implement layered search directories can keep the
    /// default implementation, which returns `None`.
    fn resolve_include_next(
        &self,
        _name: &str,
        _including_file: Option<&str>,
        _quoted: bool,
        _after_origin: IncludeOrigin,
    ) -> Option<(ResolvedInclude, IncludeOrigin)> {
        None
    }
}

/// One include file resolved by an [`IncludeProvider`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedInclude {
    /// Canonical name of the resolved include.
    pub name: String,
    /// Source text contents of the include file.
    pub content: String,
}

/// A provider that resolves nothing outside the embedded headers.
pub struct NoIncludes;

impl IncludeProvider for NoIncludes {
    fn read_include(&self, _name: &str) -> Option<String> {
        None
    }
}
