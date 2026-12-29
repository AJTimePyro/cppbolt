mod builtin;

use crate::parser::*;

impl Parser {
    pub(in crate::parser) fn is_type_start(&self) -> bool {
        match self.peek() {
            TokenKind::KwInt
            | TokenKind::KwLong
            | TokenKind::KwChar
            | TokenKind::KwBool
            | TokenKind::KwFloat
            | TokenKind::KwDouble
            | TokenKind::KwUnsigned
            | TokenKind::KwSigned
            | TokenKind::KwShort
            | TokenKind::KwVoid
            | TokenKind::KwAuto
            | TokenKind::KwConst
            | TokenKind::KwConstexpr
            | TokenKind::KwDecltype
            | TokenKind::KwTypename
            | TokenKind::KwAlignas => true,
            TokenKind::Ident(id) if id == "volatile" => true,
            TokenKind::ColonColon => self.is_qualified_type_start(0, String::new(), true),
            TokenKind::Ident(id)
                if self.known_call_templates.contains(id)
                    && !self.known_types.contains(id)
                    && self.is_template_call_ahead() =>
            {
                false
            }
            TokenKind::Ident(_) if self.allow_unknown_types => true,
            TokenKind::Ident(id) if self.peek_ahead(1) == &TokenKind::ColonColon => {
                self.is_qualified_type_start(1, id.clone(), false) || self.is_active_type_param(id)
            }
            TokenKind::Ident(id) => {
                !self.is_local_name(id)
                    && (matches!(
                        id.as_str(),
                        "nullptr_t" | "size_t" | "ptrdiff_t" | "wchar_t" | "char16_t" | "char32_t"
                    ) || self.known_types.contains(id)
                        || (self.is_known_template(id) && self.peek_ahead(1) != &TokenKind::LParen)
                        || self.is_active_type_param(id)
                        || self.type_aliases.contains_key(id)
                        || self
                            .scoped_name_candidates(id)
                            .iter()
                            .any(|name| self.enum_underlying.contains_key(name))
                        || self.resolve_active_struct_scope_type(id).is_some()
                        || self
                            .active_struct_scopes
                            .iter()
                            .rev()
                            .any(|s| self.known_types.contains(&format!("{s}::{id}"))))
            }
            _ => false,
        }
    }

    fn is_qualified_type_start(&self, mut i: usize, mut name: String, allow_stream: bool) -> bool {
        while self.peek_ahead(i) == &TokenKind::ColonColon {
            let TokenKind::Ident(sub) = self.peek_ahead(i + 1) else {
                break;
            };
            // The prefix accumulated so far is the owner of the next component.
            // Only an alias owner makes `M::member` a declaration when the
            // member itself is not registered yet: a class owner is ambiguous
            // with a static member or member template (`C::n`, `Static::f<int*>`).
            // A following `(` is a call (or functional cast) of an unknown
            // member, as in `Static::f(x)`, so the expression reading wins there.
            if !name.is_empty()
                && self.is_alias_owner(&name)
                && self.peek_ahead(i + 2) != &TokenKind::LParen
            {
                return true;
            }
            name = if name.is_empty() {
                sub.clone()
            } else {
                format!("{}::{}", name, sub)
            };
            i += 2;
            if matches!(sub.as_str(), "size_t" | "ptrdiff_t" | "nullptr_t")
                || (allow_stream && matches!(sub.as_str(), "string" | "ostream" | "istream"))
                || self.known_types.contains(sub)
                || self.known_types.contains(&name)
                || self.known_templates.contains(sub)
                || self.known_templates.contains(&name)
                || self.type_aliases.contains_key(sub)
                || self.type_aliases.contains_key(&name)
                || self.is_scope_resolved_known(&name)
            {
                return true;
            }
        }
        false
    }

    /// Candidate spellings of `name` from the enclosing scopes, innermost
    /// first: the current class, the current namespace from full to empty,
    /// then namespaces opened by using-directives.
    fn scoped_name_candidates(&self, name: &str) -> Vec<String> {
        let mut candidates = Vec::new();
        if let Some(scope) = self.active_struct_scopes.last() {
            candidates.push(format!("{}::{}", scope, name));
        }
        let mut prefix = self.current_namespace.join("::");
        while !prefix.is_empty() {
            candidates.push(format!("{}::{}", prefix, name));
            match prefix.rfind("::") {
                Some(index) => prefix.truncate(index),
                None => prefix.clear(),
            }
        }
        for ns in self.open_namespaces.iter().rev() {
            candidates.push(format!("{}::{}", ns, name));
        }
        candidates
    }

    /// True when `name` is a registered type, alias or template in an
    /// enclosing scope. A nested-name-specifier is parsed without its
    /// qualifier, so the bare spelling alone is not decisive.
    fn is_scope_resolved_known(&self, name: &str) -> bool {
        self.scoped_name_candidates(name).iter().any(|candidate| {
            self.known_types.contains(candidate)
                || self.type_aliases.contains_key(candidate)
                || self.known_templates.contains(candidate)
        })
    }

    /// Resolves a qualified alias against the enclosing scopes before the
    /// global bare-alias table, matching unqualified lookup order.
    fn resolve_scope_qualified_alias(&self, id: &str) -> Option<Type> {
        if !id.contains("::") {
            return None;
        }
        self.scoped_name_candidates(id)
            .into_iter()
            .find_map(|candidate| self.type_aliases.get(&candidate).cloned())
    }

    pub(in crate::parser) fn is_alias_owner(&self, name: &str) -> bool {
        if self.type_aliases.contains_key(name)
            || self
                .scoped_aliases
                .iter()
                .rev()
                .any(|scope| scope.contains_key(name))
        {
            return true;
        }
        // Class-scope typedefs register qualified (`S::traits_type`), so
        // also try the enclosing-scope spellings of the plain name.
        if self
            .scoped_name_candidates(name)
            .iter()
            .any(|candidate| self.type_aliases.contains_key(candidate))
        {
            return true;
        }
        self.active_struct_scopes.iter().any(|scope| {
            let has_alias = |owner: &str| {
                self.struct_member_aliases
                    .get(owner)
                    .is_some_and(|aliases| aliases.iter().any(|a| a == name))
            };
            has_alias(scope)
                || scope
                    .split('<')
                    .next()
                    .is_some_and(|stripped| stripped != scope.as_str() && has_alias(stripped))
        })
    }

    pub fn parse_type(&mut self) -> Result<Type, CompileError> {
        let _guard = self.enter_type()?;
        let base_type = self.parse_specifier_type_inner()?;
        self.parse_declarator_prefix(&base_type)
    }
    /// Parses a complete type-id, including parenthesized function- and
    /// member-function-pointer declarators (`int (S::*)(int) const`).
    pub(in crate::parser) fn parse_type_id(&mut self) -> Result<Type, CompileError> {
        let _guard = self.enter_type()?;
        let base_type = self.parse_specifier_type_inner()?;
        if self.is_function_pointer_declarator_ahead() {
            return Ok(self.parse_function_pointer_declarator(base_type, None)?.0);
        }
        self.parse_declarator_prefix(&base_type)
    }

    /// Parses the type specifiers of a declaration: the builtin or named type
    /// with its `const` qualifiers.
    ///
    /// Pointer, reference and array suffixes bind to an individual declarator
    /// name, so `parse_declarator` applies them separately. That is what makes
    /// `int *a, b;` declare `a` as `int *` and `b` as `int`.
    pub(in crate::parser) fn parse_specifier_type(&mut self) -> Result<Type, CompileError> {
        let _guard = self.enter_type()?;
        self.parse_specifier_type_inner()
    }

    fn parse_specifier_type_inner(&mut self) -> Result<Type, CompileError> {
        let mut is_const = false;
        let mut is_typename = false;
        let mut alignas_specs = Vec::new();
        loop {
            if self.peek() == &TokenKind::KwConst || self.peek() == &TokenKind::KwConstexpr {
                self.advance();
                is_const = true;
            } else if matches!(self.peek(), TokenKind::Ident(id) if id == "volatile") {
                // Volatile is not a distinct Wasm type; top-level cv is
                // ignored in function parameter types per C++17.
                self.advance();
            } else if self.peek() == &TokenKind::KwTypename {
                self.advance();
                is_typename = true;
            } else if self.peek() == &TokenKind::KwAlignas {
                alignas_specs.push(self.parse_alignas_spec()?);
            } else {
                break;
            }
        }

        if is_typename && !matches!(self.peek(), TokenKind::ColonColon | TokenKind::Ident(_)) {
            return Err(CompileError::new(
                "'typename' must be followed by a qualified name",
                self.current().line,
                self.current().col,
            ));
        }

        let mut base_type = match self.peek() {
            TokenKind::KwVoid
            | TokenKind::KwBool
            | TokenKind::KwChar
            | TokenKind::KwInt
            | TokenKind::KwShort
            | TokenKind::KwLong
            | TokenKind::KwFloat
            | TokenKind::KwDouble
            | TokenKind::KwAuto
            | TokenKind::KwSigned
            | TokenKind::KwUnsigned => self.parse_builtin_type()?,
            TokenKind::KwDecltype | TokenKind::ColonColon | TokenKind::Ident(_) => {
                self.parse_named_type(is_typename)?
            }
            _ => {
                return Err(CompileError::new(
                    format!(
                        "Expected type specifier, found {}",
                        self.peek().diagnostic_name()
                    ),
                    self.current().line,
                    self.current().col,
                ));
            }
        };

        if is_const {
            base_type = Type::Const(Box::new(base_type));
        }

        loop {
            if self.peek() == &TokenKind::KwConst || self.peek() == &TokenKind::KwConstexpr {
                self.advance();
                base_type = Type::Const(Box::new(base_type));
            } else {
                break;
            }
        }
        for spec in alignas_specs {
            base_type = spec.wrap_type(base_type);
        }
        Ok(base_type)
    }

    /// Parses one declarator: the pointer, reference and `const` prefixes that
    /// bind to the name, the name, and its array suffix.
    ///
    /// `specifiers` is the declaration's specifier type, so every declarator of
    /// a declaration starts from the same base type.
    pub(in crate::parser) fn parse_declarator(
        &mut self,
        specifiers: &Type,
        name_error: &str,
    ) -> Result<(Type, String), CompileError> {
        let ty = self.parse_declarator_prefix(specifiers)?;
        if self.is_function_pointer_declarator_ahead() {
            return self.parse_function_pointer_declarator(ty, Some(name_error));
        }
        let tok = self.advance().clone();
        let name = match tok.kind {
            TokenKind::Ident(id) => id,
            _ => {
                return Err(CompileError::new(name_error, tok.line, tok.col));
            }
        };
        Ok((self.parse_array_suffix(ty)?, name))
    }

    /// Parses the pointer, reference and `const` prefixes of one declarator.
    pub(in crate::parser) fn parse_declarator_prefix(
        &mut self,
        specifiers: &Type,
    ) -> Result<Type, CompileError> {
        let mut ty = specifiers.clone();
        loop {
            if self.is_member_pointer_prefix_ahead_from(0) {
                let class_name = self.parse_member_pointer_class_prefix()?;
                ty = Type::MemberPointer {
                    class_name,
                    member_type: Box::new(ty),
                };
                continue;
            }
            match self.peek() {
                TokenKind::Star => {
                    self.advance();
                    ty = Type::Pointer(Box::new(ty));
                }
                TokenKind::AndAnd => {
                    self.advance();
                    ty = Type::RvalueReference(Box::new(ty));
                }
                TokenKind::Amp => {
                    self.advance();
                    if self.peek() == &TokenKind::Amp {
                        self.advance();
                        ty = Type::RvalueReference(Box::new(ty));
                    } else {
                        ty = Type::Reference(Box::new(ty));
                    }
                }
                TokenKind::KwConst => {
                    self.advance();
                    ty = Type::Const(Box::new(ty));
                }
                _ => break,
            }
        }
        Ok(ty)
    }

    fn parse_named_type(&mut self, is_typename: bool) -> Result<Type, CompileError> {
        let ty = match self.peek() {
            TokenKind::KwDecltype => self.parse_decltype_specifier()?,
            TokenKind::ColonColon | TokenKind::Ident(_) => {
                let is_absolute = self.peek() == &TokenKind::ColonColon;
                let is_abs_std = is_absolute
                    && matches!(self.peek_ahead(1), TokenKind::Ident(ns) if ns == "std")
                    && self.peek_ahead(2) == &TokenKind::ColonColon;
                let raw_id = self.parse_qualified_name()?;
                if is_typename && !raw_id.contains("::") {
                    return Err(CompileError::new(
                        "'typename' must be followed by a qualified name",
                        self.current().line,
                        self.current().col,
                    ));
                }
                let id = self.resolve_namespace_alias(&raw_id);
                let needs_root = is_absolute && !is_abs_std && !QualifiedName::new(&id).in_std();
                let rooted = if needs_root {
                    format!("::{id}")
                } else if is_abs_std && !QualifiedName::new(&id).in_std() {
                    format!("std::{id}")
                } else {
                    id.clone()
                };
                self.check_type_disambiguators(&id, is_typename)?;
                if (self.is_active_type_param(&id)
                    || self.is_known_template(&id)
                    || self.is_template_member_type(&id)
                    || is_typename
                    || self.last_qualified_template_kw
                    || self.allow_unknown_types)
                    && self.peek() == &TokenKind::Lt
                {
                    let args = self.parse_template_args()?;
                    let name = if is_absolute {
                        rooted
                    } else {
                        self.qualify_template_name(id)
                    };
                    Type::TemplateInstance { name, args }
                } else if !is_absolute && self.is_active_type_param(&id) {
                    Type::TypeParam(id)
                } else if self.is_known_template(&id) {
                    Type::Struct(rooted)
                } else if id == "size_t" {
                    Type::UnsignedInt
                } else if id == "ptrdiff_t" {
                    Type::Int
                } else if id == "wchar_t" {
                    Type::WideChar
                } else if id == "char16_t" {
                    Type::Char16
                } else if id == "char32_t" {
                    Type::Char32
                } else if !is_absolute
                    && let Some(scoped) = self.resolve_active_struct_scope_type(&id)
                {
                    scoped
                } else if !is_absolute
                    && let Some(alias) = self
                        .scoped_aliases
                        .iter()
                        .rev()
                        .find_map(|scope| scope.get(&id).cloned())
                        .or_else(|| self.resolve_scope_qualified_alias(&id))
                        .or_else(|| self.type_aliases.get(&id).cloned())
                {
                    alias
                } else if is_absolute
                    && !(self.global_plain_type_names.contains(&id)
                        && !QualifiedName::new(&id).in_std())
                    && let Some(alias) = self.type_aliases.get(&id).cloned()
                {
                    alias
                } else if !is_absolute
                    && let Some(ns_ty) = (1..=self.current_namespace.len()).rev().find_map(|len| {
                        let candidate =
                            format!("{}::{}", self.current_namespace[..len].join("::"), id);
                        self.known_types.contains(&candidate).then_some(candidate)
                    })
                {
                    self.enum_or_struct_type(ns_ty)
                } else if self.enum_underlying.contains_key(&id) {
                    self.enum_type(&id)
                } else if !is_absolute
                    && let Some(ns) = self.open_namespaces.iter().find(|ns| {
                        self.known_types.contains(&format!("{}::{}", ns, id))
                            && (ns.as_str() != "std"
                                || self.std_plain_type_names.contains(&id)
                                || !self.global_plain_type_names.contains(&id))
                    })
                {
                    self.enum_or_struct_type(format!("{}::{}", ns, id))
                } else if !is_absolute && let Some(std_enum) = self.implicit_std_enum(&id) {
                    self.enum_or_struct_type(std_enum)
                } else if self.known_types.contains(&id) {
                    Type::Struct(rooted)
                } else {
                    let fallback = self.resolve_named_struct_fallback(
                        &id,
                        is_typename,
                        (self.current().line, self.current().col),
                    )?;
                    if needs_root && let Type::Struct(s) = fallback {
                        Type::Struct(format!("::{s}"))
                    } else {
                        fallback
                    }
                }
            }
            _ => unreachable!(),
        };
        Ok(ty)
    }

    fn implicit_std_enum(&self, name: &str) -> Option<String> {
        if !self.std_plain_type_names.contains(name) || self.global_plain_type_names.contains(name)
        {
            return None;
        }
        let qualified = format!("std::{name}");
        self.enum_underlying
            .contains_key(&qualified)
            .then_some(qualified)
    }

    fn enum_or_struct_type(&self, name: String) -> Type {
        if let Some(underlying) = self.enum_underlying.get(&name).cloned() {
            Type::enum_fixed(self.normalize_std_name(name), underlying)
        } else {
            Type::Struct(name)
        }
    }

    fn qualify_template_name(&self, id: String) -> String {
        if id.contains("::") || self.is_active_type_param(&id) {
            return id;
        }
        let current =
            (!self.current_namespace.is_empty()).then(|| self.current_namespace.join("::"));
        for ns in current.iter().chain(self.open_namespaces.iter().rev()) {
            let full = format!("{ns}::{id}");
            let plain = QualifiedName::new(&full).plain();
            if self.known_templates.contains(&full) {
                return full;
            }
            if self.known_templates.contains(plain) {
                return plain.to_string();
            }
        }
        id
    }

    fn resolve_active_struct_scope_type(&self, id: &str) -> Option<Type> {
        // Unqualified lookup in a class body also finds inherited type
        // names ([class.member.lookup]): walk each active scope and its
        // transitive bases.
        for scope in self.active_struct_scopes.iter().rev() {
            let mut queue: Vec<String> = vec![scope.clone()];
            let mut visited: HashSet<String> = HashSet::default();
            while let Some(cur) = queue.pop() {
                if !visited.insert(cur.clone()) {
                    continue;
                }
                // Alias keys are registered under the defining class's
                // written name; a specialization spelling
                // (`Base<T>::member`) must also try the stripped name.
                let mut owners = vec![cur.clone()];
                if let Some(stripped) = cur.split('<').next()
                    && stripped != cur
                {
                    owners.push(stripped.to_string());
                }
                for owner in &owners {
                    let scoped = format!("{}::{}", owner, id);
                    if let Some(alias) = self.type_aliases.get(&scoped).cloned() {
                        return Some(alias);
                    }
                    if self.enum_underlying.contains_key(&scoped) {
                        return Some(self.enum_type(&scoped));
                    }
                    if self.known_types.contains(&scoped) {
                        return Some(Type::Struct(scoped));
                    }
                }
                if let Some(bases) = self.struct_bases.get(&cur).or_else(|| {
                    self.struct_bases
                        .iter()
                        .find(|(k, _)| {
                            crate::name::QualifiedName::new(k)
                                .matches(crate::name::QualifiedName::new(&cur))
                        })
                        .map(|(_, v)| v)
                }) {
                    for base in bases {
                        queue.push(base.clone());
                    }
                }
            }
        }
        None
    }

    /// The enum type named `name`, carrying the underlying type of its
    /// declaration when it is known ([dcl.enum]/5).
    pub(in crate::parser) fn enum_type(&self, name: &str) -> Type {
        let underlying = self.enum_underlying.get(name).cloned().unwrap_or(Type::Int);
        Type::enum_fixed(name, underlying)
    }
}
