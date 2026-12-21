#pragma once

// Fancy-pointer allocator for the unordered_map tests.
//
// FancyAlloc names the rebound allocator directly (`rebind<U>` is an alias):
// allocator_traits is satisfied by its template-rebind fallback here, and this
// form is what keeps the table's instantiations unchanged.

#include <cstddef>

#include "../common/fancy_ptr.h"

template <class T>
struct FancyAlloc {
    typedef T value_type;
    typedef FancyPtr<T> pointer;
    typedef FancyPtr<const T> const_pointer;
    typedef size_t size_type;
    typedef std::ptrdiff_t difference_type;
    template <class U> using rebind = FancyAlloc<U>;

    int id;
    explicit FancyAlloc(int i = 0) : id(i) {}
    FancyAlloc(const FancyAlloc& o) : id(o.id) {}
    template <class U> FancyAlloc(const FancyAlloc<U>& o) : id(o.id) {}
    pointer allocate(size_type n) {
        return pointer(static_cast<T*>(::operator new(n * sizeof(T))));
    }
    void deallocate(pointer q, size_type) { ::operator delete(q.operator->()); }
    size_t max_size() const { return 1024; }
    bool operator==(const FancyAlloc& o) const { return id == o.id; }
    bool operator!=(const FancyAlloc& o) const { return id != o.id; }
};
