# ADR 0017: RTTI via Generated Type Records

## Status

Accepted. Supersedes the RTTI exclusion in [ADR 0005](0005-no-exceptions-rtti.md).

## Context

[ADR 0005](0005-no-exceptions-rtti.md) excluded RTTI (`typeid`, `dynamic_cast`)
to keep vtables simple: entries carry only function pointers plus
this/return adjustments, with no RTTI pointer and no offset-to-top header.
That exclusion became untenable once virtual inheritance landed: the
standard downward conversion from a virtual-base pointer is only legal via
`dynamic_cast`, so static downcasts must be rejected and users need the
dynamic form. Itanium-style RTTI headers would shift every vptr and touch
all dispatch code.

cppbolt is whole-program and single-module: every instantiated class's
layout — base subobject offsets, virtual-base offsets, vbptr/vbtable data —
is known statically at codegen time.

## Options Considered

### Option 1: Itanium vtable headers (offset-to-top + type_info pointer)

- Pros: familiar layout, lazy per-class records.
- Cons: changes the vptr/vtable format everywhere (dispatch, PMF entries,
  deleting dtors); large blast radius for no benefit in a closed module.

### Option 2: Generated side-table records (chosen)

Per-class records emitted beside the vtables: `[name_ptr, type_id,
(base_id, complete-object offset)*]` for every unambiguous base, a
directory of record addresses indexed by type id, and a side table mapping
installed vtable addresses to type ids. A hand-emitted
`__cppbolt_dynamic_cast` helper identifies the dynamic type from the vptr
through the side table, then computes
`complete = src - offset[src_class]`, `result = complete + offset[tgt_class]`
from the dynamic type's record. No vtable format change.

## Decision

Implement Option 2.

- Pointer `dynamic_cast` (downcast, cross-cast, virtual-base downcast,
  `void*`, null) via the side-table helper. Sema requires a polymorphic
  source and related source/target classes; static downcasts from virtual
  bases remain rejected with a diagnostic pointing at `dynamic_cast`.
- Reference `dynamic_cast` throws `std::bad_cast` on failure (requires
  `<typeinfo>` for the exception type).
- `typeid` returns pointers to the same records, whose first two words
  are `(name pointer, type id)` — exactly the layout of the declared
  `std::type_info` in our `<typeinfo>` header. Non-class types allocate
  records on demand with ids continuing after the class ids.
- Conversions between member-pointer types remap full descriptors
  (slot + encoded adjustment) by virtual key, since slot numbering is
  per-layout in this compiler.

## Consequences

- Vtable format unchanged; RTTI data costs a few words per class plus
  per-base pairs.
- `type_info::name()` returns the compiler's class-name spelling
  (implementation-defined, as the standard allows).
- Secondary-base tables whose vptr cell collides with the primary cell
  (a secondary base under a shared virtual base) are kept in
  `StructLayout::dropped_vtables` and emitted uninstalled. A registry
  block of `(primary_table_addr, decl_id, secondary_addr)` triples maps
  each complete class's loaded primary vptr to its dropped tables;
  `__cppbolt_pmf_registry_lookup` resolves them at PMF apply and at
  direct virtual dispatch. Formation encodes such slots as
  `adj = -(4097 + decl_id)`; conversion remaps installed descriptors to
  registry descriptors and back by virtual key, and registry
  descriptors pass through conversion untouched, which makes PMF
  equality route-invariant. We keep that equality behavior even where
  Itanium-derived compilers distinguish `vf` routes, since the standard
  leaves those comparisons unspecified in practice. A registry miss
  (standalone object of the declaring class) falls back to the loaded
  primary table.
