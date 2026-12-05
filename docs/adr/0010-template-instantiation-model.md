# ADR 0010: Template Instantiation Model and Two-Phase Lookup

## Status
Accepted

## Context
Compiling templated standard library headers like `<vector>`, `<utility>`, and `<algorithm>` requires class and function templates with type parameters (`stdlib/vector`, `stdlib/utility`, `stdlib/algorithm`, `src/ast/template.rs`, `src/sema/templates/functions/registry.rs`). Standard C++ uses two-phase lookup: unqualified names bind in the definition context, and dependent calls add ADL candidates at instantiation. Real headers also need out-of-class member method definitions, member function templates inside class templates and plain structs, dependent member type aliases, and multi-arity overload sets.

## Options Considered
- Option 1: Two-phase lookup conforming to ISO C++.
  - Keeps definition-time bindings stable when later declarations would otherwise win overload resolution.
  - Lets dependent calls find functions in the associated namespaces of their instantiated arguments.
  - Adds a definition-time snapshot of visible overloads and an ADL candidate pass to the existing instantiation path.
- Option 2: Single-phase lookup at instantiation time.
  - Fits the existing pipeline with no extra state, but a declaration later in the file can rebind a name in an earlier template.

## Decision
1. Two-phase name lookup (`src/ast/template.rs`, `src/sema/declarations/register.rs`, `src/sema/overloads/adl.rs`).
   `Program` stores template declarations as `TemplateDecl` nodes. When we register declarations, we record the overloads and template identities visible at each function template's definition, keyed by name, line and column. While we re-analyze a substituted template body or signature, ordinary unqualified lookup and function-template candidate collection only see that recorded set. A declaration that appears later in the file cannot rebind the name. Member templates use the same snapshot when a pending method body is analyzed. Dependent calls also collect ADL candidates from the instantiated argument types and merge them with the ordinary set. The same definition-time versus instantiation-time classification covers binary and unary operator expressions. ADL reaches hidden friends of a class, including friend function templates declared in classes and class-template specializations, but ordinary lookup does not. We resolve types when a concrete specialization is requested (`src/sema/templates/non_type/dependencies.rs`).

2. Canonical specialization identity (`src/sema/templates/classes/instantiate.rs`).
   We name each specialization using its template name and canonical argument types (such as `Holder<int>` or `std::vector<int>`). We cache instantiated struct and function declarations in `Sema` so identical specializations reuse the same generated definitions. Only completed specializations enter the cache: a specialization still being built lives on the instantiation stack, and a failed one restores the state it wrote so a later request can retry it (`src/sema/templates/classes/transaction.rs`).

3. Lazy member function instantiation (`src/sema/templates/classes/methods.rs`, `src/sema/expressions/unary.rs`).
   We lay out fields and register member function signatures when instantiating a class template. We defer member function body analysis and emission until called or referenced, permitting template arguments that do not support unused member methods. Non-virtual destructors instantiate eagerly alongside virtual methods so synthesized cleanup logic can drop values on scope exit.

4. Out-of-class template method resolution (`src/sema/declarations/records.rs`).
   When the parser encounters `template <typename T> void Class<T>::method()`, we look up the primary class template and attach the method AST directly to its declaration before any instantiation occurs.

5. Member function templates (`src/sema/initialization/constructors.rs`, `src/sema/templates/classes/methods.rs`).
   Member methods declaring their own template parameters (such as `pair(U1&&, U2&&)` or `DefaultLess::operator()<T>`) bypass eager class method registration and register into `member_templates`. We deduce their arguments and synthesize concrete methods during call resolution. For non-template structs, instantiated methods synthesize into dedicated struct declarations so codegen compiles them with concrete types.

6. Instantiated dependent type aliases (`src/sema/templates/resolve_types.rs`).
   When instantiating a class template that declares member type aliases (such as `using iterator = T*`), we substitute the template arguments into the target type and register the qualified alias (such as `std::vector<int>::iterator` resolving to `int*`).

7. Multi-arity function template candidate sets (`src/sema/templates/functions/resolve.rs`).
   Function template registration maintains a candidate vector for each identifier. Overload resolution filters candidates by parameter count and default arguments before argument deduction, allowing overloads like `sort(first, last)` and `sort(first, last, comp)` to coexist.

8. Recursion depth budget (`src/sema/templates/classes/transaction.rs`, `src/sema/templates/classes/instantiate.rs`).
   We cap recursion depth at 500 levels, rejecting recursive template expansions with an explicit diagnostic before exhausting the WebAssembly call stack. The stack and depth counter are unwound on every exit path, including errors, so a rejected expansion cannot leave later instantiations artificially deep.

9. Nested class instantiation in class templates (`src/sema/templates/classes/nested.rs`).
   When instantiating a class template containing member struct declarations (such as `AVLTree<T>::Node`), we capture nested AST declarations in `TemplateClass` and clone them with outer type arguments substituted. Each nested struct receives its qualified canonical name (such as `std::detail::AVLTree<int, int>::Node`), computes its record layout, and registers synthesized lifecycle hooks and member methods.

10. Dependent type specifiers and typename disambiguation (`src/parser/types/parse.rs`, `src/sema/templates/classes/nested.rs`).
    We parse the `typename` prefix before qualified type specifiers in template and function declarations (`typename T::iterator`). Semantic analysis resolves dependent names through qualified alias tables and registered nested types, rejecting unqualified `typename` specifiers and non-type dependent names with distinct diagnostics.

11. Eager constructor dependency analysis (`src/sema/initialization/constructors.rs`, `src/sema/statements/analyze.rs`).
    When analyzing an instantiated constructor, semantic analysis inspects member initializer expressions and base class subobjects after parameter bindings enter scope. Dependent default constructors for member subobjects and array elements instantiate immediately, populating member layouts and destructor cleanups before WebAssembly code emission.

## Consequences
### Positive
- Reuses existing AST substitution and struct layout routines without separate uninstantiated typing passes (`src/sema/templates/substitution/`, `tests/templates_operators/template_class_basic.cpp`).
- Unused member methods are neither analyzed nor emitted to WebAssembly, keeping output binaries compact (`tests/templates_operators/template_lazy_member.cpp`).
- Standard containers like `std::vector` and `std::pair` compile and execute with full RAII semantics, dynamic growth, and range-based for loops (`tests/stdlib/vector/vector_basic.cpp`, `tests/stdlib/iterator/iterators_range_for.cpp`).
- Associative containers `std::map`, `std::set`, and their backing `detail::AVLTree` compile cleanly with full nested node structures, balance rotations, and iterator traversals (`tests/stdlib/map/map_basic.cpp`, `tests/stdlib/set/set_basic.cpp`, `tests/stdlib/map/differential_fuzz.cpp`).
- Sorting algorithms with default or custom comparators resolve correctly across multiple arities (`tests/stdlib/algorithm/algorithm_sort.cpp`, `tests/stdlib/algorithm/sort_comparator.cpp`).

### Negative / Trade-offs
- Ill-formed non-dependent expressions in uninstantiated template bodies do not trigger compile errors unless an instantiation requests them.
- Friend declarations are never added to an ordinary lookup snapshot. A hidden friend reaches a non-dependent call only through definition-time ADL and a dependent call through instantiation-time ADL, so a friend introduced after a template definition is invisible to that template's non-dependent calls.
- Hidden friends of base classes are found through ADL for a derived-class argument. Layouts keep base names as written, so base association and derived-to-base conversion canonicalize them against the derived class's enclosing namespace.
