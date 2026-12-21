//! Friend-class access checks.

use crate::sema::*;

impl Sema {
    /// Whether the class currently being analyzed is a friend of `class_name`
    /// or of one of its bases ([class.friend], [class.access.base]/5.2).
    pub(super) fn is_friend_class_of(&self, class_name: &str) -> bool {
        let Some(current) = self.current_class.as_deref() else {
            return false;
        };
        let current = QualifiedName::new(current).plain().to_string();
        let mut visited = crate::collections::HashSet::default();
        let mut queue = vec![class_name.to_string()];
        while let Some(class) = queue.pop() {
            if !visited.insert(class.clone()) {
                continue;
            }
            let plain = QualifiedName::new(&class).plain();
            let friends = self
                .friend_classes
                .get(&class)
                .or_else(|| self.friend_classes.get(plain));
            if friends.is_some_and(|names| {
                names
                    .iter()
                    .any(|friend| friend_class_matches(friend, &current))
            }) {
                return true;
            }
            if let Some(layout) = self.struct_layouts.get(&class) {
                queue.extend(layout.base_classes.iter().cloned());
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
