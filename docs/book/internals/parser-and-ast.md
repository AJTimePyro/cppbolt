# Parser & AST Internals

The parser transforms the flat token stream into a structured Abstract Syntax Tree (`ast::Program`), implemented in `src/parser/` and defined in `src/ast/`.

---

## 1. Role in the Pipeline

1. **Grammar Parsing (Recursive Descent)**: Parses top-level declarations (functions, structs, classes, globals, enums, type aliases, templates, specializations) and statements (`if`, `while`, `for`, `switch`, `return`, compound blocks). Recognizes out-of-class constructor and destructor definitions across nested namespace and class qualifiers without requiring return type specifiers.
2. Expression parsing starts in `src/parser/expressions/precedence.rs`. Precedence climbing handles binary operators, including `.*` and `->*`, and ternary conditionals. `prefix.rs` parses prefix operators and named casts. `primary.rs` handles primary expressions, calls, subscripts, and member access. `src/parser/qualified_names.rs` parses qualified names, including dependent template segments.
3. **Per-Construct Recursion Budgeting**: To prevent thread stack exhaustion when compiling deep programs in WebAssembly engines, the parser tracks recursion limits via `DepthCounters` across expressions, parentheses, call arguments, statements, and blocks.

---

## 2. Key Data Structures

The parser records token ranges for complete-class contexts in
`src/parser/classes/deferred.rs`. It parses member and friend bodies, default
arguments, exception specifications and member initializers again after the
outermost class closes. Those regions can see members declared later, including
members of the enclosing class.

- `Program` contains `declarations`, type aliases, and names of deleted functions.
- `Decl` covers functions, friends, globals, records, enums, namespaces and
  templates. `TemplateParam` retains pack markers and template-template
  parameter signatures.
- `Stmt` contains a `StmtKind` and its source line and column. `StmtKind::If`
  holds ordered branches, an optional else statement, and an `is_constexpr`
  flag. `VarDeclGroup` holds declarators that share the surrounding scope.
- `Expr::IntLiteral` stores the value as an `i128` and retains its parsed
  type. Call and operator expressions carry dependency information for
  instantiation-time ADL. `Expr::Cast` records the cast kind and target type.
- `Type::Function` stores its return type, parameter types and qualifiers,
  including the ellipsis for variadic function types. `Type::LongDouble`
  stays distinct from `Double` and lowers to the same Wasm `f64` type.

## 3. Error Handling & Invariants

- **Syntax Errors**: Emitted via `CompileError::new(..., line, col).with_kind(ErrorKind::Syntax)` when an expected token (e.g. semicolon, identifier, closing delimiter) is missing.
- **Nesting Depth Guards**: Bounded by `src/depth.rs`:
  - Expressions: max 4,000
  - Parentheses: max 1,600
  - Compound blocks: max 1,600
  - Statements: max 1,600
  If any depth counter exceeds its budget, parsing terminates immediately with `ErrorKind::Internal` ("Nesting depth exceeds the supported limit").
- The parser diagnoses unsupported syntax where it encounters it. Semantic
  analysis checks constraints that require resolved types, such as cast
  validity and reference binding.

---

## 4. Real Input & AST Example

This example shows the declaration, block and expression nodes for a simple function.

### Input C++ Source
```cpp
int main() {
    int a = 10 + 20;
    return a;
}
```

### Resulting AST shape

```text
Program.declarations
  Function main -> Int
    Compound
      VarDecl a: Int
        Binary Add
          IntLiteral(10, Int)
          IntLiteral(20, Int)
      Return
        Identifier a
```
