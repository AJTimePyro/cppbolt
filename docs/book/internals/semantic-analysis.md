# Semantic Analysis Internals

The semantic analysis stage validates the Abstract Syntax Tree, computes record memory layouts, resolves symbols, checks type conversions, and scores function overloads, implemented in `src/sema/`.

---

## 1. Role in the Pipeline

1. `src/sema/declarations/register.rs` registers declarations during translation-unit analysis. `src/sema/symbols/lookup.rs` manages scopes and resolves names.
2. **Record Layout & Alignment**: Computes struct field offsets, overall sizes, and alignment padding according to the 32-bit ILP32 target model (`src/sema/classes/layout.rs`).
3. **Vtable Layout & Hierarchy Analysis**: Analyzes single, linear, multiple, and virtual inheritance hierarchies, computes base subobject offsets, identifies pure virtual methods (`= 0`), and assigns vtable function pointer slots in base-prefix order. Virtual base classes add shared subobjects, transitive `virtual_bases` and `virtual_base_offsets` in the complete-object layout, and a `vbptr_offset` for each subobject that needs dynamic base adjustment. Virtual-base member pointers resolve the base offset through the vbptr at application time; converting through a virtual base is rejected. RTTI queries feed `StructLayout` base records and `uses_rtti`.
4. **Implicit Method Synthesis & Copy Suppression**: Synthesizes default constructors, copy constructors, copy assignment operators, move constructors, move assignment operators, and destructors (`src/sema/classes/implicit_lifecycle.rs`, `src/sema/classes/implicit_copy_move.rs`). Copy operations recursively copy base subobjects before member fields. Declaring user move operations suppresses implicit copy operations. Copying move-only types (`std::unique_ptr`) is rejected across variable initialization, assignment, call arguments, and return statements.
5. **Overload Resolution Ranking & Value Categories**: Implements standard overload ranking rules to pick the best function or constructor candidate and detect ambiguous calls (`src/sema/overloads/ranking.rs`). Categorizes expressions as lvalues, prvalues, or xvalues. Rvalues bind to `const T&` or `T&&`, with exact value-category bonuses favoring rvalue references over const lvalue references.
An overloaded dereference that returns a scalar prvalue has no object address. Codegen materializes that value into temporary storage before binding it to a reference parameter; class and reference returns keep their existing address representation. Built-in comparisons between two class operands apply user-defined conversions when no comparison operator is viable.

6. **Forwarding References & Reference Collapsing**: Detects forwarding references in function templates (`template <typename T> void f(T&&)`) and applies standard reference collapsing rules (`&` + `&&` -> `&`, `&&` + `&&` -> `&&`) during template argument deduction (`src/sema/templates/deduction/arguments.rs`). Condition declarations (`if (int x = f())`, `switch`, `while`) bind one declarator in a selection or loop scope, re-initialize it on each `while` iteration, and accept dependent `typename T::type` forms; parenthesized initializers, multiple declarators, and structured bindings are rejected. Templates require `typename` before dependent qualified types; unqualified use is diagnosed at parse time.
7. **Type Inference, Conversions & Qualification**: Annotates expression nodes with resolved concrete types, validates assignments, arithmetic conversions, multi-level pointer `const` qualification rules, null pointer constant conversions (`0`, `0u`, `nullptr`), and C++17 copy elision rules.
8. **Compile-Time Constant Expression Evaluation**: Evaluates integral, floating-point, pointer and object expressions for non-type template parameters, array bounds, switch cases, and static assertions. Integral and floating-point evaluation share the call interpreter and its depth and step budgets. `ConstHeap` (`src/sema/constexpr/heap.rs`) gives every local, field, array element and temporary an `ObjectId` slot with a `Place` path, so references, pointers, mutation through `this`, and const tracking share identity instead of flat name maps. Member calls track the receiver and reference bindings so writes can reach the caller, including when the caller uses the return value. The evaluator rejects invalid operations reached during evaluation, such as signed overflow, an out-of-range floating-to-integer cast, or an invalid pointer dereference. See `src/sema/constexpr/eval.rs` and `src/sema/constexpr/floating_point.rs`.
9. **Template Specialization & Alias Expansion**: Resolves primary class templates, explicit (full) specializations (`template <> struct S<int>`), and partial specializations (`template <typename T> struct S<T*>`) by matching arguments against each pattern and comparing matches by deduction in both directions (`src/sema/templates/specialization/select.rs`, `src/sema/templates/specialization/ordering.rs`). Resolves alias templates (`template <typename T> using Alias = Target;`) during type lookup (`src/sema/templates/aliases.rs`).
10. **AST Desugaring**: Lowers high-level syntax nodes (such as range-based `for` loops in `src/sema/statements/range_for.rs` and structured bindings in `src/sema/statements/structured_bindings.rs`) into standard scoped primitives. Synthesizes pointer and iterator bounds while preserving RAII and loop control flow in both free functions and member methods.
11. **Closure Synthesis & Lambda Desugaring**: Synthesizes unique anonymous closure structs (`__lambda_N`) for C++17 lambda expressions (`src/sema/expressions/lambdas.rs`), generating fields for captures, constructor initialization, `operator()` call signatures, return type deduction, and static `__invoke` trampoline methods for implicit conversion to C function pointers.
12. **Recursive `operator->` Resolution**: Resolves chained member-arrow accesses recursively until a raw pointer is reached, enforcing cycle detection and receiver `const` propagation (`src/sema/expressions/member_access.rs`).
13. **List Initialization**: Resolves braced initializers (`src/sema/initialization/analyze.rs`) across direct-list, copy-list, and value-initialization contexts. Enforces C++17 narrowing rules ([dcl.init.list] p7) and `explicit` constructor rejection in copy contexts, resolves aggregate base subobjects, and implements C++17 aggregate brace elision ([dcl.init.aggr] p11) for nested array and aggregate members. Braced arguments stay as `Expr::InitializerList` until the selected constructor or function parameter is known, then materialize as `Expr::TypedInitList`; template deduction also derives `initializer_list<T>` element types directly from braced arguments.
14. **Parameter Pack Substitution & Expansion**: Expands parameter packs at compile time across expressions, types, base class lists, and constructor initializers (`src/sema/templates/packs/expand.rs`). Validates that multiple packs expanded within the same pattern have identical lengths, rejects unexpanded parameter packs with clear diagnostics, lays out multiple base subobjects with offset adjustments, and evaluates `sizeof...(pack)` constant queries (`src/sema/constexpr/eval.rs`).
15. **Function Template Partial Ordering**: Analyzes and orders function templates per C++11 [temp.func.order] in `src/sema/templates/functions/ordering.rs`, scoring type specificity and treating non-pack parameters as strictly more specialized than parameter packs. Integrates partial ordering into overload resolution ([over.match.best]) in `src/sema/expressions/calls/analyze.rs`.

Dependent `noexcept` specifications are retained in `Sema::noexcept_exprs` after substitution and evaluated when a `noexcept` operand is analyzed, so allocator traits and static members from the instantiated specialization are available. For assignment operators, `src/sema/exceptions/specifications.rs` selects the overload with the ordinary argument-scoring machinery.

Variable templates use the deduction machinery in `src/sema/templates/specialization/deduce.rs`. The registry checks for an explicit specialization, then orders matching partial specializations by testing deduction in both directions (`src/sema/templates/variables/instantiate.rs`, `src/sema/templates/specialization/ordering.rs`). It caches the instantiated definition under the resolved argument list, so a type alias or an omitted default can name the same object as the expanded argument list.

Class, alias, and variable templates complete omitted arguments in `src/sema/templates/deduction/defaults.rs`. Function templates use the same default evaluator after deduction. It sees only preceding bindings, even when deduction has already bound later parameters. A substitution failure in a function default discards the candidate. An error in a class instantiated while evaluating the default can still abort compilation.

Compiler-backed traits in `src/sema/templates/type_traits.rs` evaluate fixed-width-construction, assignability, destructibility, and swappability queries from selected constructors/operators and retained `noexcept` expressions. Standard layout, trivial copyability, trivial default constructibility, and `is_convertible` read the recorded class layout or simulate copy-initialization, including enumeration conversion rules. The public Wasm headers call `__cppbolt_*` intrinsic names that the native headers map to host `__is_*` builtins.

---

## 2. Key Data Structures

- `TemplateArg` keeps type and template arguments, including template
  parameter signatures. Non-type arguments can hold typed or untyped
  integers, object addresses, references or null values. Pack arguments
  store their elements together for substitution.
- `Sema` stores symbols, layouts, overloads, aliases, template definitions
  and specialization state. `global_vars` contains variable symbols and
  `struct_layouts` contains completed record layouts.
- `StructLayout` records size and alignment, fields, direct and inherited
  base offsets, access, virtual slots and final members. Virtual-base classes
  also record `virtual_bases`, `virtual_base_offsets`, `vbptr_offset`,
  dropped secondary vtables, and the RTTI-visible base records.
- `FunctionSig` records parameter and result types, qualifiers and defaults.
  The variadic qualifier controls both overload ranking and the hidden Wasm
  argument described in [code generation](wasm-codegen.md#variadic-calls).
- `Sema::uses_rtti` marks programs that need generated RTTI records; RTTI
  helpers answer `dynamic_cast` and `typeid` queries, and the code generator
  emits the side tables described in [ADR 0017](../adr/0017-rtti-side-table.md).

---

## 3. Overload Resolution Ranking

A call spelled with leading `::` bypasses class-scope method redirection; global qualification is part of the selected function identity.

When a call expression matches multiple candidates, `src/sema/overloads/ranking.rs` scores each parameter conversion against the provided arguments using five rank tiers:

1. **Exact Match**: Argument type equals parameter type (or identical enum/primitive). Exact matches reward matching value categories, such as an rvalue argument binding directly to an rvalue reference `T&&`.
2. **Reference Binding**: Binding an lvalue to `T&` or `const T&`, or binding an rvalue to `const T&` (with an rvalue-to-const-ref conversion rank penalty).
3. **Promotion**: Numeric promotion (`char`/`short` -> `int`, `float` -> `double`).
4. **Standard Conversion**: Derived-to-base pointer conversion, array decay, pointer qualification conversion (`T*` -> `const T*`), null pointer conversion, pointer-to-void conversion, and numeric widening or narrowing. Direct-initialization also admits `nullptr` to `bool`.
5. **User-Defined Conversion**: Implicit single-argument converting constructor.

Between viable candidates with identical base ranks, overload scoring awards a bonus to exact value category alignments: an rvalue argument strictly prefers `T&&` over `const T&`. Member operators use the same scoring on explicit arguments through `select_member_overload`, so an iterator's offset and distance overloads are ranked by their parameters rather than declaration order. Function arguments and references to functions decay to pointers to the underlying function type before scoring, and derived-to-base conversions compare qualified class names before falling back to unqualified spellings. Built-in binary conversions are applied only when a same-named candidate is actually viable.

### Ambiguity Detection
If two candidates have identical rank scores across all arguments, overload resolution halts with:
```text
file.cpp:line:col: error: call of overloaded 'func(...)' is ambiguous
```
Verified by `tests/c_basics/functions/overload_resolution.cpp` and `tests/negative/ambiguous_overload_call.cpp`.

### Template Candidate Substitution
The compiler forms function and member template candidates by substituting template arguments into the declaration's signature (return type and parameter types) in `src/sema/templates/substitution/functions.rs`. A failure there is a `SubstitutionFailure` (`src/diagnostics/mod.rs`): the compiler discards the candidate and continues overload resolution (`src/sema/templates/functions/resolve.rs`, `src/sema/initialization/constructors.rs`). Signature substitution records a qualified type whose original spelling depends on a template parameter as `Type::DependentNested`, including inside default template arguments and function types. `resolve_signature_type` (`src/sema/templates/resolve_types.rs`) resolves it through member aliases registered for the instantiated base class. A missing nested type becomes a `SubstitutionFailure`, while an error from instantiating the base class stays hard. Class member aliases are substituted and resolved the same way during instantiation, so an invalid nested type fails the class instead of staying opaque. Errors from a selected specialization's body are also hard. When every candidate is rejected, the diagnostic lists every rejection reason. For member templates, it also includes the conversion failure that ruled out the candidate. The winner reuses the signature formed during selection, and the compiler substitutes only its body. Member template bodies are substituted only after selection, so a discarded candidate registers no method.

### Class Template Deduction

`src/sema/templates/deduction/class_arguments.rs` deduces class templates from variable initializers. Viable candidates come from constructors, user-defined guides and the C++17 copy deduction candidate; each candidate is scored with the ordinary conversion machinery, then ordered by function-template partial ordering and the deduction-specific tie-breakers. The injected class name in constructor signatures is restored to the dependent specialization before deduction. The same candidate machinery also serves functional-style expressions and `new` expressions; braced arguments are interpreted according to whether the selected class has an initializer-list constructor.

Class partial-specialization matching binds the template name in a pattern like `F<T, Args...>` along with its type arguments. The matcher checks the bound template’s parameter list and retains its qualified name and the formal parameter signature for substitution. Selection compares matching patterns by deduction in both directions. See `src/sema/templates/specialization/deduce.rs` and `src/sema/templates/specialization/arguments.rs`.

### Qualified Definitions of Template Members

After the declarator-id of an out-of-line member definition, the parser
opens the owner's class scope for the parameters, exception specification
and body. A leading return type still needs qualification for member types.
When attaching a definition without retained defaults, semantic analysis uses
the definition's parameter names in the body.

The parser's stacked-header path in `src/parser/templates/variables.rs` handles
variables and functions. A qualified class definition such as `A<T>::M` reaches
class-template specialization registration, which expects template arguments
on the last name component. Supporting these definitions requires carrying all
template headers through parsing and matching them against the owner chain.
Attach the body to the nested declaration inside the selected owner definition.
Updating only the lookup table would leave outer instantiation copying the old
declaration. Retaining forward-declaration state lets registration distinguish
a definition from a redefinition.

A static data member specialization such as `template <> int A<int>::n = 7;`
needs a definition associated with the concrete owner and field. Ordinary
member definitions attach an initializer to the primary template, while the
variable-template registry expects a template-id for the field itself. Store the
specialized definition by canonical owner and member, validate it against the
declared field, and select it before registering the specialization's storage.
The declaration-order check must distinguish a declaration without an
initializer from a definition and reject specialization after instantiation.

### Template Argument Completeness

`form_class_specialization` matches the declaration, resolves arguments by
parameter kind, folds non-type arguments and fills defaults. It records a
`SpecializationKey` made from the matched template and canonical arguments.
The key lets different spellings, such as an omitted default and its explicit
value, find the same definition. Codegen and diagnostics still use rendered
names. A spelling shared by two distinct keys is ambiguous in the identity
registry. See `src/sema/templates/classes/identity.rs` and `completion.rs`.

`complete_class_specialization` selects and instantiates the definition.
`complete_object_type` requests completion for cases that need a layout or
members, including by-value objects, base classes, `sizeof`, and member lookup.
An error inside a requested class body remains a hard error even if an
overload candidate triggered the request. Invalid substitutions in a
candidate's immediate context can still discard just that candidate.

Some type-resolution paths still request completion as they resolve arguments.
For example, `std::conditional_t<true, int, Bomb<int>>` can instantiate the
unused `Bomb<int>`. See the [logical traits limitations](../stdlib/type_traits.md#known-limitations-and-unsupported-functionality).

### Template Instantiation State

Class completion uses `class_completion` to cache successful definitions by
key. The spelling-based `instantiation_stack` detects recursive body
instantiation. Formation has a separate recursion guard for expansion of
arguments and defaults.

Before selecting the definition, `InstantiationSnapshot` captures the tables
that completion can write. A failure restores layouts, aliases, globals,
functions, synthesized declarations, member registrations and identity
mappings from that snapshot. Alias expansion during formation happens before
the snapshot. A failed function-template analysis also clears its in-progress
marker so a later request can retry.

Snapshots and speculative `Sema` clones share large tables such as class
templates and pending method bodies through `Shared<T>` in `src/sema/state.rs`.
Mutable access uses `Rc::make_mut`, so a write copies a table while another
owner still holds it. A failed completion can restore the saved values, and a
discarded probe leaves the original tables intact.

Assignment checking tracks active `(target, value)` pairs while searching
converting constructors. It stops on a repeated pair or when it reaches the
conversion depth cap.

### Compound Assignment and Pending Methods
A compound-assignment expression on a class type runs ordinary member-overload selection on its explicit argument. Selecting an overload also instantiates its pending definition, so codegen can resolve the function index for a class-template specialization. Without that step the operator stayed pending and the call lowered to built-in scalar arithmetic.

For a class-template specialization, member declarations and pending bodies are registered before friend bodies are analyzed. A friend may call a member of its enclosing specialization, so the member must be visible during analysis; the body itself stays lazy. Eager analysis of virtual and destructor bodies still happens after class services and layout are complete. Registering declarations first while leaving bodies pending keeps friend lookup and destruction working together.

### Expression-SFINAE Checking
`decltype` operands are resolved by `resolve_decltype_type` (`src/sema/expressions/decltype.rs`). It clones `Sema`, binds the formed signature's parameters in a scope on the clone, and analyzes a clone of the operand. The active `Sema` instance is untouched, so a rejected candidate cannot influence later candidates. `resolve_signature_types` resolves and binds parameter types sequentially before resolving subsequent parameters, allowing later parameters or trailing return types to reference earlier ones (`f(T x, decltype(x) y)`). The disposable probe clone isolates speculative analysis and prevents recursive re-entry. A parenthesized lvalue operand yields `T&`. An unparenthesized id-expression or member access reads the declared type from the symbol table, preserving reference members and dropping receiver-added const qualifiers. An error from the expression itself is tagged `ErrorKind::Substitution` and discards only that candidate. An error from instantiating another template sets `speculative_hard` on the clone and stays hard; `sizeof` and `alignof` both propagate errors from resolving their type operand. Global symbols are seeded before type expressions are resolved, so an operand can name a global variable in a field or parameter type.

### Two-Phase Lookup and ADL
`register_declarations` (`src/sema/declarations/register.rs`) records the overloads and template identities visible at each function template's definition in `Sema::template_definition_functions`, keyed by name, line and column. During candidate selection, `substitute_template_function_sig` and `instantiate_function_template` (`src/sema/templates/functions/resolve.rs`) set `current_template_identity` while they re-analyze a signature or body. `find_call_candidates` (`src/sema/overloads/ranking.rs`) limits ordinary unqualified lookup to that definition-time set, and `try_resolve_function_template_call` applies the same filter to template candidates. A template sees its own identity, so self-recursion works. Member templates use the snapshot when `instantiate_pending_method` analyzes a pending body. Callees already rewritten to a mangled name bypass the filter but still reach ADL, which applies to names shared with builtins like `free`. Qualified calls use ordinary lookup only.

For an unqualified call, `adl_candidates` walks the instantiated argument types and collects associated namespaces and classes (`src/sema/overloads/adl.rs`). Class, enum, pointer, reference, array, function, and template-instance types contribute their entities, and base classes contribute theirs. Pointer-to-member types contribute the member type and the class. Enclosing classes of nested types are associated classes; the walk stops at the innermost enclosing namespace, and a class at global scope associates the global namespace. The helper looks up namespace-scope functions in each associated namespace and hidden friends in each associated class. It merges those signatures with the ordinary candidates, deduplicated by mangled name. `try_resolve_function_template_call` finds friend function templates in `hidden_friend_templates`, keyed by specialization, through the associated classes of the call arguments.

A call is dependent when substitution changes its callee or arguments, or when `dependent_call_positions` finds a template parameter, the injected class name of the enclosing template, or a local variable of dependent type among the original arguments (`src/sema/templates/functions/dependence.rs`). Local variables initialized with dependent expressions (`auto x = t;`) are tracked as dependent names so subsequent calls use instantiation-time ADL. One walker runs once at registration to record dependent positions for both calls and operator expressions. The classification is stored by source position because substitution erases parameter names before analysis while preserving node positions across nested instantiations. A non-dependent call inside a template filters namespace-scope ADL overloads through the definition snapshot. Hidden friends can come from an associated class completed during body analysis. A dependent call retains instantiation-time ADL. Ordinary lookup of a non-function declaration suppresses ADL, so a local variable hides a same-named function and a call through it is diagnosed instead of binding to an ADL candidate. Binary and unary operator analysis receives the same dependence flag, so non-dependent operators use definition-time lookup and dependent operators retain instantiation-time ADL. The compiler diagnoses a non-dependent class-type operator with no definition-visible overload instead of leaving codegen to bind a later declaration.

A friend function defined in a class is emitted ahead of the class and registered under its mangled name plus an association with the class (`src/ast/decl.rs`, `src/sema/declarations/register.rs`), so ordinary lookup cannot see it. Class-template friends are stored on `TemplateClass` and registered for the concrete specialization when instantiated (`src/sema/templates/classes/instantiate.rs`), keyed by the specialization name. Different specializations therefore expose only their own friends. A friend function template keeps its own template parameters while enclosing class parameters are substituted. Semantic analysis registers it in `hidden_friend_templates` for the owning class or specialization until ADL finds it: a plain class registers the template as declared, while a specialization registers it after substitution.

Invalid dependent calls inside a signature's `decltype` follow the speculative path described above and reject only that candidate. Errors from instantiating another template stay hard. A static const member resolved through a class template is also registered under its call-site spelling, so dependent non-type conditions such as `!has_value<T>::value` can read it.

---

### Class member lookup

`src/sema/classes/member_set.rs` tracks declarations separately from the base
subobjects through which lookup found them. A class's own declarations end
the search, including declarations introduced by `using`. Each direct base
adds its index to the front of its paths, so sibling branches have disjoint
paths in the non-virtual hierarchy. Equal declaration sets keep their first
declaration list and concatenate their paths. Different sets produce an
ambiguous lookup. The member-kind filter is applied after this merge: a data
member in the derived class still hides a same-named base function when the
caller is looking only for methods.

A single static declaration can be reached through several subobjects.
Lookup keeps its declaring symbol and storage. For an instance member, the
caller also checks that the receiver reaches a unique subobject.

Access checks for an inherited member and for a class-scope using-declaration
use the class that declared the access. Member and friend contexts of the class
that introduced a private or protected using-declaration can use the selected
member. Friend access granted by a base class does not grant access to a
private using-declaration introduced by a derived class. Object field access
also reports ambiguity when lookup finds one declaration through multiple
distinct base subobjects.

Enum representation is stored under the declaration's qualified name. Type
lookup checks the current namespace and open namespaces before selecting an
enum, so an enum in another namespace cannot shadow an unrelated global type.
Enumerator values use `i128` internally to retain the full signed and unsigned
64-bit range; values are checked against the enum's underlying type, including
an implicit successor after the largest enumerator.

## 4. Record Layout & Vtable Example

Given a polymorphic class hierarchy:

```cpp
struct Base {
    int id;
    virtual void run();
};

struct Derived : public Base {
    double value;
    void run() override;
    virtual void extra();
};
```

The semantic analyzer produces the following `StructLayout` for `Derived`:
- `size`: 16 bytes (ILP32: 4 bytes `vptr` at offset 0, 4 bytes `id` at offset 4, 8 bytes `value` at offset 8).
- `align`: 8 bytes (due to `double` alignment requirement).
- `has_vtable`: `true`
- `vtable_slots`: `["Derived::run", "Derived::extra"]` (derived `run` replaces `Base::run` at slot 0; `extra` is appended at slot 1).
- `base_offsets`: `[("Base", 0)]`
