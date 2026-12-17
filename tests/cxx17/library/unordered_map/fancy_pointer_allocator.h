#pragma once

// Minimal fancy-pointer allocator for the unordered_map tests.
//
// pointer_traits requires the rebind member to name the rebound pointer
// directly (`FancyPtr<T>::rebind<U>` must be `FancyPtr<U>`), so it is an alias
// here rather than the `struct rebind { typedef ... other; }` form.

#include <cstddef>
#include <new>

template <class T>
struct FancyPtr {
    typedef T element_type;
    typedef T value_type;
    typedef std::ptrdiff_t difference_type;
    typedef FancyPtr pointer;
    typedef T& reference;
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
