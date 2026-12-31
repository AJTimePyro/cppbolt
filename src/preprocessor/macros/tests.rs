use super::*;

fn expand(definitions: &[&str], line: &str) -> Result<String, Box<dyn std::error::Error>> {
    let mut preprocessor = Preprocessor::new();
    for definition in definitions {
        preprocessor.parse_define(definition, 1)?;
    }
    Ok(preprocessor.expand_line(line))
}

#[test]
fn rescans_object_like_replacements() -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(expand(&["A 1", "B A"], "return B-1;")?, "return 1-1;");
    Ok(())
}

#[test]
fn self_and_mutual_recursion_terminate() -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(expand(&["A A"], "A")?, "A");
    assert_eq!(expand(&["A B", "B A"], "A")?, "A");
    Ok(())
}

#[test]
fn expands_function_arguments_and_rescans_body() -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(expand(&["ID(x) x", "A 7"], "ID(A)")?, "7");
    Ok(())
}

#[test]
fn rescans_expansion_with_following_invocation() -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(
        expand(&["ID(x) x", "INC(x) ((x)+1)"], "ID(INC)(4)")?,
        "((4)+1)"
    );
    assert_eq!(expand(&["G F", "F(x) ((x)+1)"], "G(4)")?, "((4)+1)");
    Ok(())
}

#[test]
fn stringizes_and_pastes_tokens() -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(expand(&["STR(x) #x"], "STR(hello)")?, "\"hello\"");
    assert_eq!(expand(&["CAT(a,b) a ## b"], "CAT(foo,bar)")?, "foobar");
    Ok(())
}

#[test]
fn raw_token_pasting_does_not_expand_operands() -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(expand(&["NUM 1", "CAT(a, b) a##b"], "CAT(NUM, 2)")?, "NUM2");
    assert_eq!(
        expand(
            &["NUM 1", "CAT_RAW(a, b) a##b", "CAT_EXP(a, b) CAT_RAW(a, b)"],
            "CAT_EXP(NUM, 2)"
        )?,
        "12"
    );
    Ok(())
}

#[test]
fn substitutes_variadic_arguments() -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(expand(&["A(...) __VA_ARGS__"], "A(1, 2)")?, "1, 2");
    assert_eq!(
        expand(&["B(x, ...) x __VA_ARGS__"], "B(1, 2, 3)")?,
        "1 2, 3"
    );
    assert_eq!(expand(&["F(...) f(0, __VA_ARGS__)"], "F()")?, "f(0, )");
    Ok(())
}

#[test]
fn empty_variadic_arguments_do_not_panic() -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(expand(&["A(...) __VA_ARGS__"], "A()")?, "");
    assert_eq!(expand(&["B(x, ...) x __VA_ARGS__"], "B(1)")?, "1 ");
    assert_eq!(expand(&["ID(x) x"], "ID()")?, "");
    Ok(())
}

#[test]
fn stringizes_and_pastes_variadic_arguments() -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(expand(&["S(...) #__VA_ARGS__"], "S(a, b)")?, "\"a, b\"");
    assert_eq!(expand(&["S(...) #__VA_ARGS__"], "S()")?, "\"\"");
    assert_eq!(expand(&["P(x, ...) x##__VA_ARGS__"], "P(a, b)")?, "ab");
    assert_eq!(expand(&["P(x, ...) x##__VA_ARGS__"], "P(a)")?, "a");
    Ok(())
}

#[test]
fn nested_variadic_macros_rescan() -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(
        expand(
            &["INNER(a, b) a + b", "OUTER(...) INNER(__VA_ARGS__)"],
            "OUTER(1, 2)"
        )?,
        "1 + 2"
    );
    Ok(())
}

#[test]
fn multibyte_separator_before_call_does_not_panic() -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(expand(&["A √"], "A (1)")?, "√ (1)");
    Ok(())
}

#[test]
fn stringification_condenses_whitespace() -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(expand(&["STR(x) #x"], "STR( a   +   b )")?, "\"a + b\"");
    Ok(())
}

#[test]
fn same_parameter_adjacent_and_non_adjacent_to_hash_hash() -> Result<(), Box<dyn std::error::Error>>
{
    assert_eq!(
        expand(&["NUM 1", "M(x) x + x##x + x + #x"], "M(NUM)")?,
        "1 + NUMNUM + 1 + \"NUM\""
    );
    Ok(())
}

#[test]
fn expands_file_and_line_across_includes_and_escapes_file()
-> Result<(), Box<dyn std::error::Error>> {
    struct HeaderIncludes;

    impl crate::source::IncludeProvider for HeaderIncludes {
        fn read_include(&self, name: &str) -> Option<String> {
            match name {
                "loc.h" => Some("const char* hf = __FILE__;\nint hl = __LINE__;\n".to_string()),
                _ => None,
            }
        }
    }

    let includes = HeaderIncludes;
    let mut preprocessor = Preprocessor::new_with_includes(&includes);
    let source = preprocessor.process_named(
        "const char* f1 = __FILE__;\nint l1 = __LINE__;\n#include \"loc.h\"\nconst char* f2 = __FILE__;\nint l2 = __LINE__;\n",
        r#"dir  name\file"name.cpp"#,
    )?;
    let lines: Vec<&str> = source.text.lines().collect();
    assert_eq!(lines[0], r#"const char* f1 = "dir  name\\file\"name.cpp";"#);
    assert_eq!(lines[1], "int l1 = 2;");
    assert_eq!(lines[2], r#"const char* hf = "loc.h";"#);
    assert_eq!(lines[3], "int hl = 2;");
    assert_eq!(lines[4], r#"const char* f2 = "dir  name\\file\"name.cpp";"#);
    assert_eq!(lines[5], "int l2 = 5;");
    Ok(())
}

#[test]
fn file_and_line_follow_stringize_and_defined_rules() -> Result<(), Box<dyn std::error::Error>> {
    let mut preprocessor = Preprocessor::new();
    let source = preprocessor.process_named(
        "#define STR(x) #x\n\
         #define XSTR(x) STR(x)\n\
         const char* raw = STR(__LINE__);\n\
         const char* exp = XSTR(__LINE__);\n\
         #if defined(__FILE__) && defined(__LINE__)\n\
         int has_defined = 1;\n\
         #else\n\
         int has_defined = 0;\n\
         #endif\n\
         #ifdef __FILE__\n\
         int has_ifdef_file = 1;\n\
         #endif\n\
         #ifdef __LINE__\n\
         int has_ifdef_line = 1;\n\
         #endif\n",
        "test.cpp",
    )?;
    assert!(source.text.contains(r#"const char* raw = "__LINE__";"#));
    assert!(source.text.contains(r#"const char* exp = "4";"#));
    assert!(source.text.contains("int has_defined = 1;"));
    assert!(source.text.contains("int has_ifdef_file = 1;"));
    assert!(source.text.contains("int has_ifdef_line = 1;"));
    Ok(())
}
