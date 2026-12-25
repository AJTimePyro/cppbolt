//! `::`-qualified names.
//!
//! The compiler treats the `std` namespace as implicit: a declaration written
//! as `std::string` is also visible as `string`, and vice versa. Every symbol
//! table therefore has to reason about both spellings. `QualifiedName`
//! centralises that rule so lookups cannot drift apart.

use std::borrow::Cow;

const STD: &str = "std::";

/// Storage name for a function-local static. The source location keeps statics
/// with the same spelling in different scopes from sharing one global.
pub fn static_local_name(function: &str, line: usize, col: usize, name: &str) -> String {
    format!("__static_{function}_{line}_{col}_{name}")
}

/// Qualifies `function` with its enclosing `class_name` so static locals in
/// methods of distinct classes or template specializations do not collide.
pub fn static_local_scope<'a>(class_name: Option<&str>, function: &'a str) -> Cow<'a, str> {
    match class_name {
        Some(cls) if !function.starts_with(cls) || !function[cls.len()..].starts_with("::") => {
            Cow::Owned(format!("{cls}::{function}"))
        }
        _ => Cow::Borrowed(function),
    }
}

/// Table key for an explicitly declared copy constructor. Constructors
/// share the class name, so the bare name cannot tell an unrelated private or
/// deleted constructor from an unavailable copy constructor.
pub fn copy_ctor_key(class_name: &str) -> String {
    format!("{class_name}#copy")
}

/// Table key for an explicitly declared move constructor.
pub fn move_ctor_key(class_name: &str) -> String {
    format!("{class_name}#move")
}

/// Table key marking an explicit copy constructor, which cannot be used in copy-initialization.
pub fn explicit_copy_ctor_key(class_name: &str) -> String {
    format!("{class_name}#explicit_copy")
}

/// Table key marking an explicit move constructor, which cannot be used in copy-initialization.
pub fn explicit_move_ctor_key(class_name: &str) -> String {
    format!("{class_name}#explicit_move")
}

/// True when the class part of an out-of-line definition `written` names the
/// declared class `declared`. The definition may omit the namespace and the
/// template arguments of the class.
pub fn class_part_matches(written: &str, declared: &str) -> bool {
    if QualifiedName::new(declared).plain() == written {
        return true;
    }
    if written.contains("::") {
        return declared.ends_with(&format!("::{written}"));
    }
    let head = written.split_once('<').map_or(written, |(head, _)| head);
    QualifiedName::new(declared).class_short_name() == head
}

/// Returns true if `name` refers to `printf` under any supported qualifier.
pub fn is_printf(name: &str) -> bool {
    name == "printf" || name == "std::printf" || name.ends_with("::printf")
}

/// Replaces whole identifiers. `::` counts as a boundary, so replacement
/// preserves the qualifier in `Adaptor::container_type`.
pub fn replace_identifier(text: &str, needle: &str, replacement: &str) -> String {
    if needle.is_empty() {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(index) = rest.find(needle) {
        let before = rest[..index]
            .chars()
            .next_back()
            .or_else(|| out.chars().next_back());
        let after = rest[index + needle.len()..].chars().next();
        let starts_token = before.is_none_or(|c| !is_identifier_char(c) && c != ':');
        let ends_token = after.is_none_or(|c| !is_identifier_char(c));
        out.push_str(&rest[..index]);
        if starts_token && ends_token {
            out.push_str(replacement);
        } else {
            out.push_str(needle);
        }
        rest = &rest[index + needle.len()..];
    }
    out.push_str(rest);
    out
}

fn is_identifier_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// A name as written in the source, with helpers for the implicit `std`
/// namespace.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct QualifiedName<'a>(&'a str);

impl<'a> QualifiedName<'a> {
    /// Creates a new qualified name reference from raw text.
    pub const fn new(raw: &'a str) -> Self {
        Self(raw)
    }

    /// Returns the underlying raw name string slice.
    pub const fn as_str(self) -> &'a str {
        self.0
    }

    /// Returns true if this name begins with `::`.
    pub fn has_root_qualifier(self) -> bool {
        self.0.starts_with("::")
    }

    /// Removes a leading `::` global-scope qualifier when present.
    pub fn strip_root(self) -> &'a str {
        self.0.strip_prefix("::").unwrap_or(self.0)
    }

    /// Returns true if this name begins with `std::`.
    pub fn in_std(self) -> bool {
        self.0.starts_with(STD)
    }

    /// True for names that do not contain a `::` qualifier.
    pub fn is_global(self) -> bool {
        !self.0.contains("::")
    }

    /// The name with the implicit `std::` qualifier removed.
    pub fn plain(self) -> &'a str {
        if self.in_std() {
            &self.0[STD.len()..]
        } else {
            self.0
        }
    }

    /// The spelling in the `std` namespace, adding the qualifier when absent.
    pub fn std_name(self) -> Cow<'a, str> {
        if self.in_std() {
            Cow::Borrowed(self.0)
        } else {
            Cow::Owned(format!("{STD}{}", self.0))
        }
    }

    /// The other accepted spelling: `plain` for a `std::` name, otherwise the
    /// `std::`-qualified name.
    pub fn alternate(self) -> Cow<'a, str> {
        if self.in_std() {
            Cow::Borrowed(self.plain())
        } else {
            self.std_name()
        }
    }

    /// The `std::` alias if this name can be spelled both ways. Class-scoped
    /// names other than `std::` have no implicit alias.
    pub fn implicit_alias(self) -> Option<Cow<'a, str>> {
        if self.0.is_empty() {
            return None;
        }
        if self.in_std() {
            let plain = self.plain();
            if plain.is_empty() {
                return None;
            }
            Some(Cow::Borrowed(plain))
        } else if self.is_global() {
            Some(self.std_name())
        } else {
            None
        }
    }

    /// The name with the implicit `std::` qualifier removed from every
    /// component, including inside template arguments.
    pub fn normalized(self) -> Cow<'a, str> {
        if !self.0.contains(STD) {
            return Cow::Borrowed(self.0);
        }
        let mut out = String::with_capacity(self.0.len());
        let mut rest = self.0;
        while let Some(index) = rest.find(STD) {
            out.push_str(&rest[..index]);
            let starts_name = out
                .chars()
                .next_back()
                .is_none_or(|c| !(c.is_alphanumeric() || c == '_'));
            if !starts_name {
                out.push_str(STD);
            }
            rest = &rest[index + STD.len()..];
        }
        out.push_str(rest);
        Cow::Owned(out)
    }

    /// True when both names refer to the same symbol.
    pub fn matches(self, other: Self) -> bool {
        let self_in_std = Self::new(self.strip_root()).in_std();
        let other_in_std = Self::new(other.strip_root()).in_std();
        let self_root_non_std = self.has_root_qualifier() && !self_in_std;
        let other_root_non_std = other.has_root_qualifier() && !other_in_std;
        if (self_root_non_std && other_in_std) || (other_root_non_std && self_in_std) {
            return false;
        }
        Self::new(self.strip_root()).plain() == Self::new(other.strip_root()).plain()
    }

    /// Splits a qualified name at separators outside template arguments.
    pub(crate) fn segments(self) -> impl Iterator<Item = &'a str> {
        let mut chars = self.0.char_indices().peekable();
        let mut start = Some(0);
        let mut depth = 0usize;
        std::iter::from_fn(move || {
            let segment_start = start?;
            while let Some((index, ch)) = chars.next() {
                match ch {
                    '<' => depth += 1,
                    '>' => depth = depth.saturating_sub(1),
                    ':' if depth == 0 && chars.next_if(|(_, ch)| *ch == ':').is_some() => {
                        start = Some(index + 2);
                        return Some(&self.0[segment_start..index]);
                    }
                    _ => {}
                }
            }
            start = None;
            Some(&self.0[segment_start..])
        })
    }

    /// The qualifier of the last segment, ignoring `::` inside template
    /// arguments. `None` when the name has no qualifier.
    pub fn parent(self) -> Option<String> {
        let segments: Vec<_> = self.segments().collect();
        (segments.len() > 1).then(|| segments[..segments.len() - 1].join("::"))
    }

    /// Extracts the unqualified class identifier, ignoring template arguments and namespace qualifiers.
    pub fn class_short_name(self) -> &'a str {
        let segment = self.segments().last().unwrap_or(self.0);
        segment.split_once('<').map_or(segment, |(head, _)| head)
    }
}

#[cfg(test)]
mod tests {
    use super::{QualifiedName, replace_identifier, static_local_name};

    #[test]
    fn normalizes_std_at_every_component() {
        assert_eq!(
            QualifiedName::new("std::vector<std::pair<int, int> >").normalized(),
            "vector<pair<int, int> >"
        );
        assert_eq!(
            QualifiedName::new("mystd::vector").normalized(),
            "mystd::vector"
        );
        assert_eq!(QualifiedName::new("::std::x").normalized(), "::x");
        assert_eq!(QualifiedName::new("a::b").normalized(), "a::b");
    }

    #[test]
    fn replaces_only_whole_identifiers() {
        assert_eq!(replace_identifier("a false b", "false", "0"), "a 0 b");
        assert_eq!(replace_identifier("false_type", "false", "0"), "false_type");
        assert_eq!(replace_identifier("xfalse", "false", "0"), "xfalse");
        assert_eq!(replace_identifier("a", "", "b"), "a");
    }

    #[test]
    fn strips_and_adds_the_std_qualifier() {
        let qualified = QualifiedName::new("std::string");
        assert!(qualified.in_std());
        assert_eq!(qualified.plain(), "string");
        assert_eq!(qualified.alternate(), "string");
        assert_eq!(qualified.std_name(), "std::string");

        let plain = QualifiedName::new("string");
        assert!(!plain.in_std());
        assert!(plain.is_global());
        assert_eq!(plain.plain(), "string");
        assert_eq!(plain.alternate(), "std::string");
    }

    #[test]
    fn leaves_class_scoped_names_alone() {
        let name = QualifiedName::new("Widget::draw");
        assert!(!name.in_std());
        assert!(!name.is_global());
        assert_eq!(name.implicit_alias(), None);
        assert_eq!(name.alternate(), "std::Widget::draw");
    }

    #[test]
    fn matches_across_the_implicit_qualifier() {
        assert!(QualifiedName::new("std::printf").matches(QualifiedName::new("printf")));
        assert!(!QualifiedName::new("printf").matches(QualifiedName::new("puts")));
    }

    #[test]
    fn static_names_distinguish_function_and_source_location() {
        assert_ne!(
            static_local_name("first", 3, 5, "value"),
            static_local_name("second", 3, 5, "value")
        );
        assert_ne!(
            static_local_name("first", 3, 5, "value"),
            static_local_name("first", 4, 5, "value")
        );
    }

    #[test]
    fn extracts_the_parent_ignoring_template_arguments() {
        assert_eq!(
            QualifiedName::new("std::sort").parent(),
            Some("std".to_string())
        );
        assert_eq!(
            QualifiedName::new("std::__split_buffer<std::pair<int, int> >::clear").parent(),
            Some("std::__split_buffer<std::pair<int, int> >".to_string())
        );
        assert_eq!(QualifiedName::new("sort").parent(), None);
    }

    #[test]
    fn extracts_class_short_name_for_nested_and_templates() {
        assert_eq!(QualifiedName::new("Foo").class_short_name(), "Foo");
        assert_eq!(
            QualifiedName::new("std::string").class_short_name(),
            "string"
        );
        assert_eq!(
            QualifiedName::new("std::vector<int>").class_short_name(),
            "vector"
        );
        assert_eq!(
            QualifiedName::new("Outer<int>::Inner").class_short_name(),
            "Inner"
        );
        assert_eq!(
            QualifiedName::new("Outer<int>::Inner<float>").class_short_name(),
            "Inner"
        );
        assert_eq!(
            QualifiedName::new("std::detail::AVLTree<int, double>::Node").class_short_name(),
            "Node"
        );
    }

    #[test]
    fn matches_out_of_line_class_parts() {
        use super::class_part_matches;
        assert!(class_part_matches("Nested", "Nested"));
        assert!(class_part_matches("Nested", "ns::Nested"));
        assert!(class_part_matches("Box<T>", "ns::Box"));
        assert!(class_part_matches("Outer::Inner", "ns::Outer::Inner"));
        assert!(!class_part_matches("Other", "ns::Nested"));
        assert!(!class_part_matches("ns::Other", "ns::Nested"));
    }

    #[test]
    fn preserves_root_qualifier_when_matching() {
        assert!(QualifiedName::new("::pair_tag").has_root_qualifier());
        assert!(!QualifiedName::new("pair_tag").has_root_qualifier());
        assert!(!QualifiedName::new("::pair_tag").matches(QualifiedName::new("std::pair_tag")));
        assert!(!QualifiedName::new("std::pair_tag").matches(QualifiedName::new("::pair_tag")));
        assert!(!QualifiedName::new("::pair_tag").matches(QualifiedName::new("::std::pair_tag")));
        assert!(!QualifiedName::new("::std::pair_tag").matches(QualifiedName::new("::pair_tag")));
        assert!(QualifiedName::new("::Box").matches(QualifiedName::new("Box")));
        assert!(!QualifiedName::new("::Box").matches(QualifiedName::new("ns::Box")));
        assert!(QualifiedName::new("::std::vector").matches(QualifiedName::new("std::vector")));
    }
}
