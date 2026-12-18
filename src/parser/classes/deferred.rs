//! Complete-class-context deferral for class members.
//!
//! Function bodies, default arguments, noexcept-specifiers and default member
//! initializers are complete-class contexts ([class.mem]/6): every name
//! declared anywhere in the class is visible there. The parser is single-pass,
//! so it captures each region's token range, finishes the class, and re-parses
//! the region with the class scope complete.
//!
//! A nested class is part of its enclosing class's member-specification, so its
//! regions are replayed at the end of the outermost class as well.

use super::parse::StructBody;
use crate::parser::*;

/// What a deferred token range becomes when re-parsed.
pub(in crate::parser) enum DeferredTarget {
    MethodBody(usize),
    ParamDefault(usize, usize),
    Noexcept(usize),
    FieldInit(usize, bool),
    MemInit(usize, usize, bool),
    FriendBody(usize),
    FriendDefault(usize, usize),
    FriendNoexcept(usize),
}

/// A token range re-parsed at the end of its class.
///
/// shortcut: nested-class regions are matched by class name; a name reused by
/// two classes in one outer class would mismatch, which valid C++ forbids.
pub(in crate::parser) struct DeferredRegion {
    pub target: DeferredTarget,
    pub start: usize,
    /// Template parameter scopes active where the region appeared.
    pub type_params: Vec<HashSet<String>>,
    /// Class scopes active where the region appeared.
    pub struct_scopes: Vec<String>,
}

/// What a range captured while parsing a member attaches to.
pub(in crate::parser) enum PendingTarget {
    ParamDefault(usize),
    Noexcept,
    MemInit(usize, bool),
}

/// A captured range that still needs its member index.
pub(in crate::parser) struct PendingRegion {
    pub target: PendingTarget,
    pub start: usize,
    pub type_params: Vec<HashSet<String>>,
}

/// The member lists a deferred region writes into.
struct DeferredMembers<'a> {
    methods: &'a mut Vec<FunctionDecl>,
    fields: &'a mut [StructFieldDecl],
    friends: &'a mut Vec<FunctionDecl>,
}

impl Parser {
    /// True when the current member body must wait for the rest of the class.
    pub(in crate::parser) fn defer_member_body(&self) -> bool {
        self.defer_class_members > 0 && !self.deferred_replay
    }

    /// Records a token range for the member being parsed.
    pub(in crate::parser) fn record_pending(&mut self, target: PendingTarget, start: usize) {
        self.pending_regions.push(PendingRegion {
            target,
            start,
            type_params: self.active_type_params.clone(),
        });
    }

    /// Skips a brace-delimited function body and records its range for the
    /// member being parsed. Returns true when it was deferred.
    pub(in crate::parser) fn defer_braced_body(&mut self) -> bool {
        if !self.defer_member_body() || self.peek() != &TokenKind::LBrace {
            return false;
        }
        let start = self.pos;
        let end = self.delimiter_ends.get(start).copied().unwrap_or(start);
        self.pending_deferred = Some((start, self.active_type_params.clone()));
        self.pos = end + 1;
        true
    }

    /// Defers a parameter default argument. Returns true when it was skipped.
    pub(in crate::parser) fn defer_param_default(&mut self) -> bool {
        if !self.defer_member_body() {
            return false;
        }
        let start = self.pos;
        self.record_pending(PendingTarget::ParamDefault(self.current_param_index), start);
        self.pos = self.skip_to_member_boundary();
        true
    }

    /// Defers a noexcept-specifier `( expr )`. Returns true when it was skipped.
    pub(in crate::parser) fn defer_noexcept_spec(&mut self) -> bool {
        if !self.defer_member_body() || self.peek() != &TokenKind::LParen {
            return false;
        }
        let start = self.pos;
        self.record_pending(PendingTarget::Noexcept, start);
        let end = self.delimiter_ends.get(start).copied().unwrap_or(start);
        self.pos = end + 1;
        true
    }

    /// Skips the tokens of one expression up to the next `,`, `;` or `)` at
    /// the current nesting level and returns the end index.
    pub(in crate::parser) fn skip_to_member_boundary(&mut self) -> usize {
        let mut i = self.pos;
        while i < self.tokens.len() {
            match self.tokens[i].kind {
                TokenKind::Comma | TokenKind::Semi | TokenKind::RParen | TokenKind::Eof => break,
                TokenKind::LParen | TokenKind::LBracket | TokenKind::LBrace => {
                    i = self.delimiter_ends.get(i).copied().unwrap_or(i) + 1;
                    continue;
                }
                _ => i += 1,
            }
        }
        i
    }

    /// Parses a class member-specification, deferring every complete-class
    /// context to the end of it. The class scope must already be active.
    pub(in crate::parser) fn parse_class_body_members(
        &mut self,
        body: &mut StructBody,
    ) -> Result<(), CompileError> {
        let nested_in_outer = self.defer_class_members > 0;
        let saved_replay = std::mem::replace(&mut self.deferred_replay, false);
        self.defer_class_members += 1;
        let mut result = Ok(());
        while self.peek() != &TokenKind::RBrace && self.peek() != &TokenKind::Eof {
            if let Err(error) = self.parse_struct_member(body) {
                result = Err(error);
                break;
            }
        }
        self.defer_class_members -= 1;
        self.deferred_replay = saved_replay;
        result?;
        if nested_in_outer {
            // The enclosing class still has members to parse; its own replay
            // visits this class's regions with the completed outer scope.
            if !body.deferred.is_empty() {
                self.nested_deferred
                    .push((body.name.clone(), std::mem::take(&mut body.deferred)));
            }
            return Ok(());
        }
        self.replay_deferred_members(body)
    }

    /// Re-parses every region deferred by this class and its nested classes
    /// now that the class scope is complete.
    fn replay_deferred_members(&mut self, body: &mut StructBody) -> Result<(), CompileError> {
        let regions = std::mem::take(&mut body.deferred);
        for region in regions {
            let members = DeferredMembers {
                methods: &mut body.methods,
                fields: &mut body.fields,
                friends: &mut body.friends,
            };
            self.replay_region(members, region)?;
        }
        self.replay_nested_deferred(&mut body.nested_structs)
    }

    fn replay_nested_deferred(&mut self, decls: &mut [Decl]) -> Result<(), CompileError> {
        for decl in decls {
            let (name, methods, fields, nested_structs) = match decl {
                Decl::StructDecl {
                    name,
                    methods,
                    fields,
                    nested_structs,
                    ..
                } => (name, methods, fields, nested_structs),
                Decl::Template(t) => match &mut t.kind {
                    TemplateKind::Class(c) => (
                        &mut c.name,
                        &mut c.methods,
                        &mut c.fields,
                        &mut c.nested_structs,
                    ),
                    _ => continue,
                },
                _ => continue,
            };
            if let Some(index) = self.nested_deferred.iter().position(|(key, _)| key == name) {
                let (_, regions) = self.nested_deferred.remove(index);
                // Nested friends are emitted before the outer replay, so no
                // region targets them.
                let mut no_friends = Vec::new();
                for region in regions {
                    let members = DeferredMembers {
                        methods,
                        fields,
                        friends: &mut no_friends,
                    };
                    self.replay_region(members, region)?;
                }
            }
            self.replay_nested_deferred(nested_structs)?;
        }
        Ok(())
    }

    fn replay_region(
        &mut self,
        members: DeferredMembers<'_>,
        region: DeferredRegion,
    ) -> Result<(), CompileError> {
        let saved_pos = self.pos;
        let saved_splits = self.shr_splits.len();
        let saved_params = std::mem::replace(&mut self.active_type_params, region.type_params);
        let saved_scopes = std::mem::replace(&mut self.active_struct_scopes, region.struct_scopes);
        let saved_replay = std::mem::replace(&mut self.deferred_replay, true);
        let result = self.replay_target(members, region.start, &region.target);
        self.deferred_replay = saved_replay;
        self.active_struct_scopes = saved_scopes;
        self.active_type_params = saved_params;
        self.pos = saved_pos;
        self.shr_splits.truncate(saved_splits);
        result
    }

    fn replay_target(
        &mut self,
        members: DeferredMembers<'_>,
        start: usize,
        target: &DeferredTarget,
    ) -> Result<(), CompileError> {
        self.pos = start;
        match target {
            DeferredTarget::MethodBody(index) => {
                let param_names = members
                    .methods
                    .get(*index)
                    .map(|m| m.params.iter().map(|p| p.name.clone()).collect())
                    .unwrap_or_default();
                self.scoped_locals.push(param_names);
                let parsed = self.parse_compound_stmt();
                self.scoped_locals.pop();
                members.methods[*index].body = Some(parsed?);
            }
            DeferredTarget::ParamDefault(method, param) => {
                let names: HashSet<String> = members
                    .methods
                    .get(*method)
                    .map(|m| {
                        m.params
                            .iter()
                            .take(*param)
                            .map(|p| p.name.clone())
                            .collect()
                    })
                    .unwrap_or_default();
                self.scoped_locals.push(names);
                let parsed = self.parse_expr_prec(2);
                self.scoped_locals.pop();
                members.methods[*method].params[*param].default_val = Some(parsed?);
            }
            DeferredTarget::Noexcept(index) => {
                self.expect(TokenKind::LParen)?;
                let expr = self.parse_expr()?;
                self.expect(TokenKind::RParen)?;
                members.methods[*index].noexcept_expr = Some(expr);
            }
            DeferredTarget::FieldInit(index, is_assign) => {
                let (line, col) = (self.current().line, self.current().col);
                let mut init = self.parse_initializer()?;
                let ty = members.fields[*index].1.clone();
                if !is_assign && let Expr::InitializerList { elements, pos } = &mut init {
                    init = Expr::TypedInitList {
                        ty,
                        elements: std::mem::take(elements),
                        pos: *pos,
                    };
                }
                members.fields[*index].2 = Some((init, line, col));
            }
            DeferredTarget::MemInit(index, init, is_brace) => {
                let param_names = Self::method_param_names(members.methods, *index);
                self.scoped_locals.push(param_names);
                let parsed = if *is_brace {
                    self.parse_brace_expr_list().map(|(args, _)| args)
                } else {
                    self.expect(TokenKind::LParen)?;
                    self.parse_paren_expr_list()
                };
                self.scoped_locals.pop();
                members.methods[*index].ctor_initializers[*init].1 = parsed?;
            }
            DeferredTarget::FriendBody(index) => {
                let param_names = Self::method_param_names(members.friends, *index);
                self.scoped_locals.push(param_names);
                let parsed = self.parse_compound_stmt();
                self.scoped_locals.pop();
                members.friends[*index].body = Some(parsed?);
            }
            DeferredTarget::FriendDefault(index, param) => {
                let names: HashSet<String> = members
                    .friends
                    .get(*index)
                    .map(|m| {
                        m.params
                            .iter()
                            .take(*param)
                            .map(|p| p.name.clone())
                            .collect()
                    })
                    .unwrap_or_default();
                self.scoped_locals.push(names);
                let parsed = self.parse_expr_prec(2);
                self.scoped_locals.pop();
                members.friends[*index].params[*param].default_val = Some(parsed?);
            }
            DeferredTarget::FriendNoexcept(index) => {
                self.expect(TokenKind::LParen)?;
                let expr = self.parse_expr()?;
                self.expect(TokenKind::RParen)?;
                members.friends[*index].noexcept_expr = Some(expr);
            }
        }
        Ok(())
    }

    fn method_param_names(methods: &[FunctionDecl], index: usize) -> HashSet<String> {
        methods
            .get(index)
            .map(|m| m.params.iter().map(|p| p.name.clone()).collect())
            .unwrap_or_default()
    }
}
