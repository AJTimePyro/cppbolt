# ADR 0012: Template Specialization, Non-Type Parameters, and Alias Templates

## Status
Accepted

## Context
Standard containers like `std::array<T, N>` and type inspection traits like `std::is_same<T, U>` require template capabilities beyond basic type-parameterized classes (`stdlib/array`, `stdlib/type_traits`, `src/ast/template.rs`, `src/sema/templates/functions/registry.rs`). Specifically, the compiler needs:
1. Non-type template parameters (NTTP) holding compile-time integral and boolean constants.
2. Compile-time constant expression evaluation to fold arithmetic, bitwise, logical, ternary, and `sizeof` expressions inside template arguments and array dimensions.
3. Explicit (full) and partial class template specialization to select optimized or specialized implementations based on argument types.
4. Alias templates (`template <typename T> using Alias = Target;`) for type transformations such as `remove_reference_t<T>`.
5. Default template arguments for type parameters and non-type parameters.

## Options Considered
- Option 1: Full C++17 constexpr interpreter with arbitrary function execution.
  Supporting general constexpr function evaluation requires executing loops, local variables, and function calls at compile time. This would introduce a heavy AST interpreter into the semantic analysis pass.
- Option 2: Dedicated integral constant fold engine and single-phase specialization matcher.
  We implement a dedicated compile-time expression evaluator for integer and boolean constant expressions, alongside pattern matching and specificity scoring during class template instantiation. This keeps the compiler compact and matches the existing single-phase template instantiation pipeline.

## Decision
1. Dedicated compile-time constant expression evaluator (`src/sema/constexpr/eval.rs`).
   We evaluate compile-time constant expressions for integral and boolean types, covering integer literals, boolean literals, unary operations (`+`, `-`, `~`, `!`), binary arithmetic (`+`, `-`, `*`, `/`, `%`), bitwise operators (`&`, `|`, `^`, `<<`, `>>`), relational and equality comparisons (`<`, `<=`, `>`, `>=`, `==`, `!=`), logical operators (`&&`, `||`), conditional ternaries (`? :`), and `sizeof` queries over types and expressions. Shift counts must fall within `[0, 128)`, and division guards against `i128::MIN / -1` and division by zero, surfacing diagnostics with accurate source line and column positions.

2. Non-type template parameters in AST and parser (`src/ast/template.rs`, `src/ast/types/mod.rs`, `src/parser/templates/declarations.rs`, `src/parser/expressions/precedence.rs`).
   We represent non-type template parameters in `TemplateParam` with an optional declared type. Non-type arguments passed to type parameters are rejected with explicit diagnostics. In expressions, template argument angle brackets `<...>` disambiguate closing delimiters `>` and `>>` from relational operators by tracking template argument nesting and parenthesized sub-expressions, rolling back split `>>` tokens if speculative type parsing backtracks. Evaluated constant arguments lower to `Type::NonType(i128)`. Dependent array dimensions require non-negative values upon template substitution.

3. Explicit and partial class template specialization (`src/sema/templates/classes/registry.rs`, `src/sema/templates/specialization/select.rs`, `src/sema/templates/classes/nested.rs`).
   We record explicit specializations (`template <> struct S<Args> { ... };`) and partial specializations (`template <Params> struct S<Pattern> { ... };`) in `Sema`. During instantiation, `resolve_instantiation_target` checks for an exact explicit specialization match first. If none matches, it scores candidate partial specializations using structural pattern matching. It ranks matches by specificity score, selecting the most specialized pattern and rejecting ambiguous ties with an explicit diagnostic. Instantiation targets from partial specializations register their nested struct declarations and member type aliases into the instantiation scope. Class partial-specialization ordering now compares matching patterns by deduction in both directions. See `src/sema/templates/specialization/ordering.rs`.

4. Alias templates (`src/sema/templates/aliases.rs`, `src/parser/templates/declarations.rs`).
   We parse `template <Params> using Name = Target;` into `TemplateKind::Alias`. When semantic analysis encounters an alias template instance, it binds the template arguments and substitutes them into the target type, unwrapping dependent aliases before instantiating concrete types.

5. Default template arguments (`src/parser/templates/parameters.rs`, `src/sema/templates/deduction/defaults.rs`).
   The parser keeps dependent default expressions for semantic analysis. A primary class, alias, or variable template requires defaults for the remaining non-pack parameters after the first default. Function templates can deduce later parameters. During instantiation, semantic analysis substitutes and evaluates each omitted default before binding the next one. The completed argument list drives specialization selection and instantiation identity.

6. Static member propagation across template inheritance and aliases (`src/sema/templates/classes/registry.rs`, `src/sema/templates/non_type/dependencies.rs`).
   When instantiating templates that inherit static constants from base classes or typedef aliases (such as `is_same<T, T>` deriving from `true_type`), `alias_static_fields` propagates static variable symbols into the derived template instance while preserving the underlying storage variable name.

## Consequences
### Positive
- Compiles `std::array<T, N>` with full iterator support, index access, bounds queries, and member methods (`tests/stdlib/array/array_basic.cpp`).
- Compiles foundational type traits in `<type_traits>` including `integral_constant`, `true_type`, `false_type`, `is_same`, `remove_reference`, and `remove_reference_t` (`tests/stdlib/type_traits/type_traits_basic.cpp`).
- Evaluates compile-time array bounds expressions cleanly across tests without runtime overhead (`tests/c_basics/pointers_arrays/constexpr_fold_basic.cpp`).
- Full and partial specializations resolve predictably according to standard C++ partial ordering rules (`tests/templates_operators/template_full_spec.cpp`, `tests/templates_operators/template_partial_spec.cpp`).

### Negative / Trade-offs
- Non-type template parameters are currently limited to integral and boolean types; floating-point and pointer NTTPs remain unsupported.
- General user-defined `constexpr` functions cannot yet be evaluated inside template arguments.
