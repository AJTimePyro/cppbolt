use super::decl::{
    Decl, FriendType, FunctionDecl, StaticAssertDecl, StructFieldDecl, UsingMemberDecl,
};
use super::expr::Expr;
use super::types::Type;

#[derive(Debug, Clone, PartialEq)]
pub struct TemplateParam {
    pub name: String,
    pub default_type: Option<Type>,
    pub template_params: Option<Vec<TemplateParam>>,
    pub param_type: Option<Type>,
    pub is_pack: bool,
    pub line: usize,
    pub col: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TemplateClass {
    pub name: String,
    /// Parsed template arguments of a specialization pattern. Kept as AST
    /// because `to_c_type()` is lossy for `decltype` operands.
    pub pattern_args: Option<Vec<Type>>,
    pub is_class: bool,
    pub is_final: bool,
    pub base_classes: Vec<String>,
    pub base_access: Vec<crate::ast::BaseAccess>,
    /// Parallel to `base_classes`: whether the base is virtual.
    pub base_virtual: Vec<bool>,
    pub fields: Vec<StructFieldDecl>,
    pub methods: Vec<FunctionDecl>,
    /// Friend functions declared in the class template. They are registered
    /// for ADL when a concrete specialization is instantiated.
    pub friends: Vec<FunctionDecl>,
    /// Friend types declared in the class template, substituted when a
    /// concrete specialization is instantiated.
    pub friend_types: Vec<FriendType>,
    pub static_fields: Vec<(String, Type, Option<Expr>)>,
    pub private_members: Vec<String>,
    /// Members declared in a protected access section.
    pub protected_members: Vec<String>,
    pub mutable_members: Vec<String>,
    /// Base types named by `using Base::Base;`, which inherit constructors.
    pub inherited_ctor_bases: Vec<String>,
    /// Class-scope using-declarations other than inherited constructors.
    pub using_members: Vec<UsingMemberDecl>,
    pub nested_structs: Vec<Decl>,
    /// Member alias names declared by this definition. A partial specialization
    /// does not inherit the typedefs of the primary template.
    pub member_aliases: Vec<String>,
    pub static_asserts: Vec<StaticAssertDecl>,
    pub alignment: Option<Type>,
}

#[derive(Debug, Clone, PartialEq)]
// The class variant is the common one; boxing it would churn every use.
#[allow(clippy::large_enum_variant)]
pub enum TemplateKind {
    Class(TemplateClass),
    Function(Box<FunctionDecl>),
    /// A C++17 deduction guide: a function template whose return type names
    /// the class template being deduced. It never becomes a callable function.
    DeductionGuide(Box<FunctionDecl>),
    Alias(String, Type),
    /// A variable template such as `template <class T> constexpr bool v = ...`.
    Variable(String, Type, Option<Expr>, Option<Vec<Type>>),
    VariableInstantiation(String, Type, Vec<Type>),
    OutOfClassVariable {
        member: Box<TemplateDecl>,
        owner_headers: Vec<Vec<TemplateParam>>,
        owner_parameter_names: Vec<Vec<String>>,
        target_owners: Vec<String>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct TemplateDecl {
    pub params: Vec<TemplateParam>,
    pub kind: TemplateKind,
    pub namespace: String,
    pub line: usize,
    pub col: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_template_param_equality() {
        let p1 = TemplateParam {
            name: "T".to_string(),
            default_type: None,
            template_params: None,
            param_type: None,
            is_pack: false,
            line: 1,
            col: 10,
        };
        let p2 = TemplateParam {
            name: "T".to_string(),
            default_type: None,
            template_params: None,
            param_type: None,
            is_pack: false,
            line: 1,
            col: 10,
        };
        assert_eq!(p1, p2);
    }

    #[test]
    fn test_template_param_pack() {
        let p = TemplateParam {
            name: "Ts".to_string(),
            default_type: None,
            template_params: None,
            param_type: None,
            is_pack: true,
            line: 1,
            col: 10,
        };
        assert!(p.is_pack);
    }
}
