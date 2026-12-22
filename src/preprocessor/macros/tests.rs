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
