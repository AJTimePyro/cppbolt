use super::*;
use crate::lexer::Lexer;

#[test]
fn test_parse_variadic_template_header_and_sizeof_pack() -> Result<(), Box<dyn std::error::Error>> {
    let code = "template <typename... Ts> void f(Ts... args) { int n = sizeof...(args); }";
    let tokens = Lexer::new(code).tokenize()?;
    let program = Parser::new(tokens).parse_program()?;
    let Some(Decl::Template(tmpl)) = program.declarations.first() else {
        return Err("expected template declaration".into());
    };
    assert_eq!(tmpl.params.len(), 1);
    assert_eq!(tmpl.params[0].name, "Ts");
    assert!(tmpl.params[0].is_pack);

    let TemplateKind::Function(ref func) = tmpl.kind else {
        return Err("expected template function".into());
    };
    assert_eq!(func.params.len(), 1);
    assert_eq!(func.params[0].name, "args");
    assert!(func.params[0].is_pack);

    let Some(ref body) = func.body else {
        return Err("expected function body".into());
    };
    let StmtKind::Compound(ref stmts) = body.kind else {
        return Err("expected compound body".into());
    };
    let StmtKind::VarDecl { ref init, .. } = stmts[0].kind else {
        return Err("expected vardecl stmt".into());
    };
    let Some(Expr::SizeofPack { name, .. }) = init else {
        return Err("expected SizeofPack expr".into());
    };
    assert_eq!(name, "args");
    Ok(())
}

#[test]
fn test_parse_variadic_class_template_and_non_type_pack() -> Result<(), Box<dyn std::error::Error>>
{
    let code = "template <typename T, typename... Rest> class Tuple {};";
    let tokens = Lexer::new(code).tokenize()?;
    let program = Parser::new(tokens).parse_program()?;
    let Some(Decl::Template(tmpl)) = program.declarations.first() else {
        return Err("expected template decl".into());
    };
    assert_eq!(tmpl.params.len(), 2);
    assert!(!tmpl.params[0].is_pack);
    assert_eq!(tmpl.params[0].name, "T");
    assert!(tmpl.params[1].is_pack);
    assert_eq!(tmpl.params[1].name, "Rest");

    let nttp_code = "template <int... Ns> void f(int...);";
    let nttp_tokens = Lexer::new(nttp_code).tokenize()?;
    let nttp_prog = Parser::new(nttp_tokens).parse_program()?;
    let Some(Decl::Template(tmpl2)) = nttp_prog.declarations.first() else {
        return Err("expected template decl 2".into());
    };
    assert!(tmpl2.params[0].is_pack);
    assert_eq!(tmpl2.params[0].name, "Ns");
    let TemplateKind::Function(ref func) = tmpl2.kind else {
        return Err("expected func".into());
    };
    assert!(func.params[0].is_pack);
    assert_eq!(func.params[0].name, "");
    Ok(())
}

#[test]
fn test_parse_variadic_pack_syntax_errors() -> Result<(), Box<dyn std::error::Error>> {
    let non_trailing_class = "template <typename... Ts, typename U> class Bad {};";
    let tokens = Lexer::new(non_trailing_class).tokenize()?;
    assert!(Parser::new(tokens).parse_program().is_err());

    let non_trailing_alias = "template <typename... Ts, typename U> using Bad = int;";
    let tokens = Lexer::new(non_trailing_alias).tokenize()?;
    assert!(Parser::new(tokens).parse_program().is_err());

    let tmpl_default_arg = "template <typename... Ts = int> void f();";
    let tokens = Lexer::new(tmpl_default_arg).tokenize()?;
    assert!(Parser::new(tokens).parse_program().is_err());

    let func_default_arg = "template <typename... Ts> void f(Ts... args = 0);";
    let tokens = Lexer::new(func_default_arg).tokenize()?;
    assert!(Parser::new(tokens).parse_program().is_err());
    Ok(())
}

#[test]
fn test_parse_sizeof_pack_on_type() -> Result<(), Box<dyn std::error::Error>> {
    let code = "template <typename... Ts> void f() { int n = sizeof...(Ts); }";
    let tokens = Lexer::new(code).tokenize()?;
    let program = Parser::new(tokens).parse_program()?;
    let Some(Decl::Template(tmpl)) = program.declarations.first() else {
        return Err("expected template decl".into());
    };
    let TemplateKind::Function(ref func) = tmpl.kind else {
        return Err("expected func".into());
    };
    let Some(ref body) = func.body else {
        return Err("expected body".into());
    };
    let StmtKind::Compound(ref stmts) = body.kind else {
        return Err("expected compound".into());
    };
    let StmtKind::VarDecl { ref init, .. } = stmts[0].kind else {
        return Err("expected vardecl".into());
    };
    let Some(Expr::SizeofPack { name, .. }) = init else {
        return Err("expected SizeofPack".into());
    };
    assert_eq!(name, "Ts");
    Ok(())
}

#[test]
fn test_parse_pack_expansion_contexts() -> Result<(), Box<dyn std::error::Error>> {
    let code = r#"
        template <typename T> T forward(T t);
        template <typename... Args>
        void g(Args... args) {
            f(args...);
            f(forward<Args>(args)...);
            int a[] = { args... };
        }
    "#;
    let tokens = Lexer::new(code).tokenize()?;
    let program = Parser::new(tokens).parse_program()?;
    let Some(Decl::Template(tmpl)) = program.declarations.get(1) else {
        return Err("expected template decl".into());
    };
    let TemplateKind::Function(ref func) = tmpl.kind else {
        return Err("expected function decl".into());
    };
    let Some(ref body) = func.body else {
        return Err("expected body".into());
    };
    let StmtKind::Compound(ref stmts) = body.kind else {
        return Err("expected compound stmt".into());
    };

    let StmtKind::Expr(Expr::Call { ref args, .. }) = stmts[0].kind else {
        return Err("expected call expr 0".into());
    };
    assert_eq!(args.len(), 1);
    assert!(
        matches!(&args[0], Expr::PackExpansion { pattern, .. } if matches!(**pattern, Expr::Identifier(ref id) if id == "args"))
    );

    let StmtKind::Expr(Expr::Call { ref args, .. }) = stmts[1].kind else {
        return Err("expected call expr 1".into());
    };
    assert_eq!(args.len(), 1);
    assert!(
        matches!(&args[0], Expr::PackExpansion { pattern, .. } if matches!(**pattern, Expr::Call { .. }))
    );

    let StmtKind::VarDecl { ref init, .. } = stmts[2].kind else {
        return Err("expected vardecl 2".into());
    };
    let Some(Expr::InitializerList { elements, .. }) = init else {
        return Err("expected initializer list".into());
    };
    assert_eq!(elements.len(), 1);
    assert!(
        matches!(&elements[0], Expr::PackExpansion { pattern, .. } if matches!(**pattern, Expr::Identifier(ref id) if id == "args"))
    );

    Ok(())
}

#[test]
fn test_parse_pack_expansion_in_base_classes_and_ctor_inits()
-> Result<(), Box<dyn std::error::Error>> {
    let code = r#"
        template <typename... Bases>
        struct Derived : public Bases... {
            Derived(Bases... args) : Bases(args)... {}
        };
    "#;
    let tokens = Lexer::new(code).tokenize()?;
    let program = Parser::new(tokens).parse_program()?;
    let Some(Decl::Template(tmpl)) = program.declarations.first() else {
        return Err("expected template decl".into());
    };
    let TemplateKind::Class(ref cls) = tmpl.kind else {
        return Err("expected class template".into());
    };
    assert_eq!(cls.base_classes, vec!["Bases...".to_string()]);
    assert_eq!(cls.methods.len(), 1);
    assert_eq!(cls.methods[0].ctor_initializers.len(), 1);
    assert_eq!(cls.methods[0].ctor_initializers[0].0, "Bases...");
    assert_eq!(cls.methods[0].ctor_initializers[0].1.len(), 1);
    Ok(())
}

#[test]
fn test_parse_pack_expansion_in_template_args() -> Result<(), Box<dyn std::error::Error>> {
    let code = r#"
        template <typename... Ts>
        struct Tuple {};

        template <typename... Args>
        void helper() {
            Tuple<Args...> t;
            Tuple<int, Args..., double> t2;
        }
    "#;
    let tokens = Lexer::new(code).tokenize()?;
    let program = Parser::new(tokens).parse_program()?;
    assert_eq!(program.declarations.len(), 2);
    Ok(())
}

#[test]
fn test_parse_pack_expansion_in_ordinary_function() -> Result<(), Box<dyn std::error::Error>> {
    let code = "void g() { f(1, args..., 2); int a[] = { 1, args..., 2 }; }";
    let tokens = Lexer::new(code).tokenize()?;
    let program = Parser::new(tokens).parse_program()?;
    let Some(Decl::Function(func)) = program.declarations.first() else {
        return Err("expected function".into());
    };
    let Some(ref body) = func.body else {
        return Err("expected body".into());
    };
    let StmtKind::Compound(ref stmts) = body.kind else {
        return Err("expected compound".into());
    };
    let StmtKind::Expr(Expr::Call { ref args, .. }) = stmts[0].kind else {
        return Err("expected call".into());
    };
    assert_eq!(args.len(), 3);
    assert!(matches!(&args[1], Expr::PackExpansion { .. }));

    let StmtKind::VarDecl { ref init, .. } = stmts[1].kind else {
        return Err("expected vardecl".into());
    };
    let Some(Expr::InitializerList { elements, .. }) = init else {
        return Err("expected init list".into());
    };
    assert_eq!(elements.len(), 3);
    assert!(matches!(&elements[1], Expr::PackExpansion { .. }));
    Ok(())
}
