//! Semantic state: the `Sema` struct and alias visibility snapshots.

use super::*;
use crate::collections::{HashMap, HashSet};

type FunctionTemplates = HashMap<String, Vec<(FunctionDecl, Vec<TemplateParam>)>>;

/// Function, using and variable visibility captured at a namespace alias
/// declaration. `None` sets mean "unrestricted", used outside alias contexts.
#[derive(Clone, Debug, Default)]
pub struct AliasVisibility {
    pub functions: HashSet<String>,
    pub usings: HashSet<String>,
    pub namespaces: Vec<String>,
    pub variables: Option<HashSet<String>>,
    pub using_targets: Option<HashMap<String, String>>,
}

/// `this` as captured by a lambda body being analyzed.
#[derive(Clone, Debug)]
pub struct LambdaThis {
    pub class: String,
    /// Closure field holding the captured object.
    pub capture: String,
    /// `[*this]`: the field is the object itself, not a pointer to it.
    pub is_copy: bool,
    pub this_type: Type,
    /// The enclosing member function is const, so member reads are const.
    pub is_const: bool,
}

/// Representation of one enumeration: its underlying integral type
/// ([dcl.enum]/5) and the type it promotes to ([conv.prom]/3-4).
#[derive(Clone, Debug)]
pub struct EnumRepr {
    pub underlying: Type,
    pub promotion: Type,
}

impl Default for EnumRepr {
    /// An enum whose declaration is not registered behaves as `int`.
    fn default() -> Self {
        Self {
            underlying: Type::Int,
            promotion: Type::Int,
        }
    }
}

#[derive(Clone, Default)]
pub struct Sema {
    /// Stable IDs for function and member-pointer exception types, assigned on
    /// first use because those types have no separate declaration registry.
    pub aux_exception_type_ids: std::cell::RefCell<HashMap<String, u32>>,
    pub canonical_class_cache: std::cell::RefCell<Option<Vec<String>>>,
    pub thrown_classes: std::cell::RefCell<HashSet<String>>,
    pub caught_classes: std::cell::RefCell<HashSet<String>>,
    pub struct_layouts: HashMap<String, StructLayout>,
    pub incomplete_structs: HashSet<String>,
    pub struct_order: Vec<String>,
    pub enum_values: HashMap<String, i128>,
    /// Constant values of instantiated static const data members, keyed by
    /// their fully qualified name. Used when such a member is a non-type
    /// template argument (e.g. `is_integral<T>::value`).
    pub static_const_values: HashMap<String, i128>,
    /// Pointer and member-pointer values of namespace-scope constexpr
    /// variables, kept by identity so equality can be folded in static_assert.
    pub static_pointer_values: HashMap<String, crate::sema::constexpr::values::ConstPointer>,
    /// Field values of namespace-scope constexpr objects, for `s.member` and
    /// `s.*pm` reads during constant evaluation.
    pub static_object_values: HashMap<String, HashMap<String, i128>>,
    /// Values of namespace-scope constexpr floating variables.
    pub static_float_values: HashMap<String, f64>,
    /// Floating field and array element values of namespace-scope constexpr
    /// objects, keyed the same way as `static_object_values`.
    pub static_object_float_values: HashMap<String, HashMap<String, f64>>,
    pub enum_types: HashMap<String, String>,
    /// Class-scope using-declarations resolved to their designated members,
    /// keyed by the declaring class ([class.member.lookup]/4).
    pub(in crate::sema) using_members:
        HashMap<String, Vec<crate::sema::classes::member_set::ResolvedUsingMember>>,
    /// Representation of each enum, keyed by declaration name and by the
    /// short name registered in `enum_types`.
    pub enum_reprs: HashMap<String, EnumRepr>,
    pub scoped_enums: HashSet<String>,
    /// Source names of functions declared `= delete`.
    pub deleted_functions: HashSet<String>,
    pub functions: HashMap<String, Vec<FunctionSig>>,
    /// Function definitions with bodies, used to evaluate constexpr calls in
    /// constant expressions (for example a defaulted non-type template
    /// argument such as `int N = dbl(sizeof(T))`).
    pub constexpr_functions: Shared<HashMap<String, Vec<crate::ast::decl::FunctionDecl>>>,
    /// Friend functions defined in a class, keyed by that class's name.
    /// Found only through ADL, never through ordinary lookup.
    pub hidden_friends: HashMap<String, Vec<FunctionSig>>,
    /// Class that owns each hoisted friend function body, keyed by the
    /// function's name and source position. A friend body is analyzed in the
    /// scope of its class ([class.friend]/7).
    pub friend_body_owners: HashMap<(String, usize, usize), String>,
    /// Friend function templates of concrete class-template specializations,
    /// keyed by the specialization they are associated with. Found only
    /// through ADL, never by ordinary unqualified lookup.
    pub hidden_friend_templates: HashMap<String, Vec<(FunctionDecl, Vec<TemplateParam>)>>,
    /// Names of bodyless friend function template declarations, keyed by the
    /// class that grants them access. The out-of-line definition is a normal
    /// namespace function; only its access rights come from the grant.
    pub friend_template_names: HashMap<String, Vec<String>>,
    /// Friend classes of each class, keyed by the befriending class. A bare
    /// template name grants every specialization ([temp.friend]/3).
    pub friend_classes: HashMap<String, Vec<String>>,
    pub global_vars: HashMap<String, VarSymbol>,
    pub scopes: Vec<Scope>,
    pub current_func_return_type: Option<Type>,
    pub current_func_decltype_auto: bool,
    pub current_frame_size: i32,
    pub struct_sizes: HashMap<String, usize>,
    pub struct_aligns: HashMap<String, usize>,
    pub current_line: usize,
    pub current_col: usize,
    pub loop_depth: usize,
    pub switch_depth: usize,
    pub try_depth: u32,
    pub var_try_depths: HashMap<String, u32>,
    pub current_class: Option<String>,
    pub current_func_name: Option<String>,
    /// True while analyzing a function with no `this` parameter, such as a
    /// friend defined in a class: class scope is visible, but instance
    /// members and `this` are not.
    pub current_func_lacks_this: bool,
    /// `this` captured by the lambda bodies currently being analyzed, innermost
    /// last. A body inside a lambda still reaches the members of the class
    /// that lexically encloses the lambda-expression ([expr.prim.lambda]/10).
    pub lambda_this: Vec<LambdaThis>,
    /// Enclosing class scopes of the lambdas being analyzed, innermost last.
    /// A lambda body still sees the enclosing class's static members and
    /// types ([expr.prim.lambda]/7).
    pub lambda_enclosing_classes: Vec<String>,
    pub open_namespaces: Vec<String>,
    pub using_decls: HashMap<String, String>,
    pub namespace_aliases: HashMap<String, String>,
    pub type_aliases: HashMap<String, Type>,
    pub alias_visibility: Shared<HashMap<String, AliasVisibility>>,
    pub class_field_visibility: Shared<HashMap<String, AliasVisibility>>,
    pub active_alias_visibility: Option<AliasVisibility>,
    /// Declaration-position contexts of `decltype` aliases, keyed by the
    /// alias name so re-resolution keeps the original bindings.
    pub decltype_alias_context: HashMap<String, AliasVisibility>,
    /// True while confirming a partial specialization: nested-type access and
    /// ambiguity failures are substitution failures in this immediate context.
    pub in_substitution_context: bool,
    /// Whether the analysis is inside the initializer of a variable.
    ///
    /// A constructor call in an initializer reports an initialization
    /// diagnostic, while a constructor call in an expression reports a call
    /// diagnostic.
    pub in_initializer: bool,
    pub(super) unevaluated_operand: bool,
    /// True while an expression is being analyzed on a disposable clone to
    /// decide a template candidate's viability.
    pub speculating: bool,
    /// Set when a nested instantiation fails during speculative analysis, so
    /// the failure stays hard instead of rejecting the candidate.
    pub speculative_hard: bool,
    /// Parameters of the signature being formed, bound when resolving a
    /// `decltype` operand that names one of them.
    pub signature_params: Vec<Param>,
    /// Target type available at the current expression site (initializer,
    /// assignment, return, cast). Used to disambiguate overloaded
    /// `&Class::member` addresses.
    pub expected_type: Option<Type>,
    pub range_for_counter: usize,
    pub lambda_counter: usize,
    pub synthesized_decls: Shared<Vec<Decl>>,
    pub current_func_is_const: bool,
    /// A dynamic_cast or typeid appears in the program (codegen emits RTTI).
    pub uses_rtti: bool,
    pub class_templates: Shared<HashMap<String, (TemplateClass, Vec<TemplateParam>)>>,
    pub class_specializations: Shared<HashMap<String, TemplateClass>>,
    pub partial_specializations:
        Shared<HashMap<String, Vec<crate::sema::templates::specialization::select::PartialSpec>>>,
    /// The definition selected when each class-template specialization was
    /// instantiated. Nested-member validation reads this instead of selecting
    /// the specialization a second time.
    pub instantiated_class_definitions: Shared<HashMap<String, TemplateClass>>,
    pub function_templates: Shared<FunctionTemplates>,
    /// Exception-specification expressions retained per resolved overload, so
    /// dependent conditions can be evaluated when a `noexcept` operand needs
    /// them rather than while a template is registered.
    pub noexcept_exprs: HashMap<String, Expr>,
    /// User-defined deduction guides, keyed by the class template name.
    pub deduction_guides: HashMap<String, Vec<(FunctionDecl, Vec<TemplateParam>)>>,
    /// Earlier or merged declaration identities associated with each kept
    /// function template identity, so two-phase visibility checks accept any
    /// prior declaration of a template whose definition appeared later.
    pub template_redecl_identities: HashMap<String, Vec<String>>,
    /// Function overloads visible when each function template was defined,
    /// keyed by `name@line:col`. Ordinary lookup inside an instantiated body
    /// only sees these, so a later declaration cannot rebind a template name.
    pub template_definition_functions: Shared<HashMap<String, HashSet<String>>>,
    /// Dependent call and operator expression sites inside each template, by
    /// source position, keyed by plain function name (`dependent_call_key`).
    /// Substitution preserves positions, so classification made on the
    /// definition AST still applies to rewritten bodies.
    pub dependent_calls: HashMap<String, HashSet<(usize, usize)>>,
    pub template_definition_usings: HashMap<String, HashSet<String>>,
    /// Declared namespace of each class, keyed by full, plain and template-head
    /// spellings. Instantiated classes are stored std-stripped, so member
    /// analysis uses this to open the enclosing namespace.
    pub class_namespaces: HashMap<String, String>,
    /// Declared namespace of each function template, keyed by its identity.
    pub template_namespaces: HashMap<String, String>,
    /// Using-declaration targets captured while a template body was analyzed,
    /// keyed by template identity and short name. Instantiation resolves
    /// dependent calls without the body's lexical scope, so it reads these.
    pub template_definition_using_targets: HashMap<String, HashMap<String, String>>,
    pub template_definition_namespaces: HashMap<String, Vec<String>>,
    /// Identity of the template whose body (or signature) is being analyzed.
    /// Set only while re-analyzing substituted template code.
    pub current_template_identity: Option<String>,
    pub alias_templates: HashMap<String, (Vec<TemplateParam>, Type)>,
    pub variable_templates: HashMap<String, (Vec<TemplateParam>, Type, Option<Expr>)>,
    pub(super) variable_specializations: HashMap<
        String,
        Vec<crate::sema::templates::variables::instantiate::VariableSpecialization>,
    >,
    pub instantiated_variable_templates: HashSet<String>,
    pub instantiated_classes: HashSet<String>,
    /// Registered definition per completed specialization. Decides re-entry
    /// independently of the spelling-keyed compatibility sets.
    pub(in crate::sema) class_completion:
        HashMap<crate::sema::templates::classes::SpecializationKey, String>,
    /// Specializations whose argument/default formation is in progress, as
    /// (matched head, raw arguments). Bounds recursive formation, which is
    /// independent of body recursion.
    pub(in crate::sema) forming_specializations: Vec<(String, Vec<Type>)>,
    /// Spellings that named a formed specialization, mapped to its identity.
    /// Definition lookup asks this before comparing spellings as strings.
    /// `None` marks a spelling that two identities render alike: it cannot
    /// name one specialization.
    pub(in crate::sema) specialization_keys:
        HashMap<String, Option<crate::sema::templates::classes::SpecializationKey>>,
    pub decl_instantiated_variables: HashSet<String>,
    pub decl_instantiated_classes: HashSet<String>,
    pub in_decl_order_walk: bool,
    pub in_converting_ctor_probe: std::cell::Cell<bool>,
    /// Memoized `has_template_converting_ctor` results, keyed by
    /// (class, debug-formatted arg type). Shared across `Sema` clones so a
    /// cache hit avoids the whole-`Sema` clone the probe otherwise needs;
    /// entries for a class are dropped when its member templates grow
    /// (see `register_instantiated_member_templates`).
    /// shortcut: invalidation is per-class only; a probe result for class
    /// A that depends on class B's later member-template registration is
    /// not refreshed. No such shape is known (a probe scores only A's
    /// substituted parameters and nested probes are suppressed); upgrade
    /// to a full clear if one is found.
    pub converting_ctor_cache: std::rc::Rc<std::cell::RefCell<HashMap<(String, String), bool>>>,
    pub instantiated_functions: HashSet<String>,
    pub implicit_ctor_calls: HashSet<String>,
    pub pending_template_methods: Shared<HashMap<String, (String, FunctionDecl)>>,
    pub(crate) deferred_methods: Vec<DeferredMethod>,
    pub(crate) deferred_static_inits: Vec<DeferredStaticInit>,
    /// Classes used as complete objects; only their bodies need checking.
    pub(crate) object_use_classes: HashSet<String>,
    pub member_templates: Shared<HashMap<String, Vec<FunctionDecl>>>,
    pub instantiation_depth: usize,
    pub instantiation_stack: Vec<String>,
    pub structs_with_dtor: HashSet<String>,
    pub structs_with_move: HashSet<String>,
    pub defer_template_array_bounds: bool,
    pub(super) depth: crate::depth::DepthCounters,
}

impl Sema {
    /// Drops memoized converting-ctor probe results for `names` (any
    /// spelling). Called whenever a class gains member templates, which
    /// can flip those results.
    pub(super) fn invalidate_converting_ctor_cache(&self, names: &[String]) {
        self.converting_ctor_cache
            .borrow_mut()
            .retain(|(cached, _), _| {
                !names
                    .iter()
                    .any(|n| QualifiedName::new(cached).plain() == QualifiedName::new(n).plain())
            });
    }

    pub(super) fn with_try_depth<T>(&mut self, depth: u32, f: impl FnOnce(&mut Self) -> T) -> T {
        let old = self.try_depth;
        self.try_depth = depth;
        let result = f(self);
        self.try_depth = old;
        result
    }

    /// Runs `f` with `class` as the current class scope and restores the
    /// previous scope afterwards, including when `f` returns an error.
    pub(super) fn with_current_class<T>(
        &mut self,
        class: &str,
        f: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let previous = self.current_class.replace(class.to_string());
        let result = f(self);
        self.current_class = previous;
        result
    }

    /// Runs `f` with `identity` as the current template identity and restores
    /// the previous identity afterwards, including when `f` returns an error.
    pub(super) fn with_template_identity<T>(
        &mut self,
        identity: String,
        f: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let previous = self.current_template_identity.replace(identity);
        let result = f(self);
        self.current_template_identity = previous;
        result
    }

    pub(super) fn with_deferred_array_bounds<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        let previous = self.defer_template_array_bounds;
        self.defer_template_array_bounds = true;
        let result = f(self);
        self.defer_template_array_bounds = previous;
        result
    }
}

/// Cloning a snapshot shares the table. A write copies it if another owner
/// still holds the old value.
#[derive(Clone, Default)]
pub struct Shared<T>(std::rc::Rc<T>);
impl<T> std::ops::Deref for Shared<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.0
    }
}
impl<T: Clone> std::ops::DerefMut for Shared<T> {
    fn deref_mut(&mut self) -> &mut T {
        std::rc::Rc::make_mut(&mut self.0)
    }
}
