#include <cstdio>
#include <iterator>
#include <memory>
#include <type_traits>
#include <utility>
#include <vector>

template <class T>
struct FancyPtr {
    typedef T element_type;
    typedef T value_type;
    typedef T* raw_pointer;
    typedef std::ptrdiff_t difference_type;
    typedef std::random_access_iterator_tag iterator_category;
    typedef FancyPtr pointer;
    typedef T& reference;
    template <class U> struct rebind { typedef FancyPtr<U> other; };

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
    template <class U> struct rebind { typedef FancyAlloc<U> other; };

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

int main() {
    using A = FancyAlloc<int>;
    std::vector<int, A> v(A(1));
    v.push_back(1);
    v.push_back(2);
    v.insert(v.begin(), 0);
    v.reserve(16);
    v.erase(v.begin());
    std::printf("size=%d first=%d last=%d\n", (int)v.size(), v[0], v[v.size() - 1]);
    int* raw = v.data();
    std::printf("data=%d sum=%d\n", raw == &v[0] ? 1 : 0, raw[0] + raw[1]);
}
