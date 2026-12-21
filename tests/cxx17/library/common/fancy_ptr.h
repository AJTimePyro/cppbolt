#pragma once

#include <cstddef>
#include <new>

#ifdef __CPP_WASM__
#include <detail/iterator.h>
#include <detail/memory/addressof.h>
#else
#include <iterator>
#include <memory>
#endif

template <class T>
struct FancyPtr {
    typedef T element_type;
    typedef T value_type;
    typedef T* raw_pointer;
    typedef std::ptrdiff_t difference_type;
    typedef std::random_access_iterator_tag iterator_category;
    typedef FancyPtr pointer;
    typedef T& reference;
    // pointer_traits reads the rebound pointer directly, so this is an alias,
    // not the `struct rebind { typedef ... other; }` form.
    template <class U> using rebind = FancyPtr<U>;

    T* p;
    FancyPtr() : p(nullptr) {}
    FancyPtr(T* q) : p(q) {}
    template <class U> FancyPtr(const FancyPtr<U>& o) : p(o.operator->()) {}
    T& operator*() const { return *p; }
    T* operator->() const { return p; }
    explicit operator bool() const { return p != nullptr; }
    FancyPtr& operator++() { ++p; return *this; }
    FancyPtr operator++(int) { FancyPtr t = *this; ++p; return t; }
    FancyPtr& operator--() { --p; return *this; }
    FancyPtr operator--(int) { FancyPtr t = *this; --p; return t; }
    FancyPtr& operator+=(difference_type n) { p += n; return *this; }
    FancyPtr& operator-=(difference_type n) { p -= n; return *this; }
    FancyPtr operator+(difference_type n) const { return FancyPtr(p + n); }
    FancyPtr operator-(difference_type n) const { return FancyPtr(p - n); }
    difference_type operator-(const FancyPtr& o) const { return p - o.p; }
    T& operator[](difference_type n) const { return p[n]; }
    bool operator==(const FancyPtr& o) const { return p == o.p; }
    bool operator!=(const FancyPtr& o) const { return p != o.p; }
    bool operator<(const FancyPtr& o) const { return p < o.p; }
    bool operator>(const FancyPtr& o) const { return p > o.p; }
    bool operator<=(const FancyPtr& o) const { return p <= o.p; }
    bool operator>=(const FancyPtr& o) const { return p >= o.p; }
    static FancyPtr pointer_to(T& r) { return FancyPtr(std::addressof(r)); }
};
