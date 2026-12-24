//! Friend access checks.

use crate::sema::*;

impl Sema {
    /// Whether the current class or function has a friend grant in this class
    /// or in one of its bases when inherited access is considered.
    pub(super) fn has_friend_access(&self, class_name: &str, include_bases: bool) -> bool {
        let current_class = self
            .current_class
            .as_deref()
            .map(|name| QualifiedName::new(name).plain());
        let current_function = self.current_func_name.as_deref().map(|name| {
            // Strip only the trailing template argument list of a specialization.
            let name = crate::sema::templates::deduction::arguments::split_template_call_name(name)
                .map_or(name, |(base, _)| base);
            QualifiedName::new(name).plain()
        });
        if current_class.is_none() && current_function.is_none() {
            return false;
        }
        let mut visited = crate::collections::HashSet::default();
        let mut queue = vec![class_name];
        while let Some(class) = queue.pop() {
            if !visited.insert(class) {
                continue;
            }
            let plain = QualifiedName::new(class).plain();
            if current_function.is_some_and(|current| {
                self.friend_template_names
                    .get(class)
                    .or_else(|| self.friend_template_names.get(plain))
                    .is_some_and(|names| names.iter().any(|name| name == current))
            }) || current_class.is_some_and(|current| {
                self.friend_classes
                    .get(class)
                    .or_else(|| self.friend_classes.get(plain))
                    .is_some_and(|names| {
                        names
                            .iter()
                            .any(|friend| friend_class_matches(friend, current))
                    })
            }) {
                return true;
            }
            if include_bases && let Some(layout) = self.struct_layouts.get(class) {
                queue.extend(layout.base_classes.iter().map(String::as_str));
            }
        }
        false
    }
}

/// True when a recorded friend name grants access to `current`. A bare
/// template name matches every specialization of that template.
fn friend_class_matches(declared: &str, current: &str) -> bool {
    let declared = QualifiedName::new(declared).plain();
    let current = QualifiedName::new(current).plain();
    if declared == current {
        return true;
    }
    if declared.contains('<') {
        return false;
    }
    let base = current.split('<').next().unwrap_or(current);
    base == declared || base.rsplit("::").next() == Some(declared)
}
