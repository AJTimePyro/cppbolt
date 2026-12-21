//! Friend declarations: the entities allowed to reach non-public members.

use crate::sema::*;

impl Sema {
    /// Records that `friend_name` may access the non-public members of
    /// `class_name` ([class.friend]). A bare template name in the set grants
    /// every specialization.
    pub(in crate::sema) fn register_class_friend(&mut self, class_name: &str, friend_name: &str) {
        if friend_name.is_empty() {
            return;
        }
        let plain = QualifiedName::new(class_name).plain().to_string();
        let mut keys = vec![class_name.to_string()];
        if plain != class_name {
            keys.push(plain);
        }
        for key in keys {
            let friends = self.friend_classes.entry(key).or_default();
            if !friends.iter().any(|name| name == friend_name) {
                friends.push(friend_name.to_string());
            }
        }
    }

    /// Registers a friend type declared in a class. A friend type that still
    /// names a template-id is resolved first so the recorded name is canonical.
    pub(in crate::sema) fn register_friend_type(
        &mut self,
        class_name: &str,
        friend_type: &crate::ast::FriendType,
        pos: (usize, usize),
    ) -> Result<(), CompileError> {
        match friend_type {
            crate::ast::FriendType::AllSpecializations(name) => {
                self.register_class_friend(class_name, name);
            }
            crate::ast::FriendType::Type(ty) => {
                let mut ty = ty.clone();
                if ty.to_c_type().contains('<') {
                    self.resolve_and_instantiate_type(&mut ty, pos.0, pos.1)?;
                }
                self.register_class_friend(class_name, &ty.to_c_type());
            }
        }
        Ok(())
    }
}
