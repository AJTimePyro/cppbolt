#include <cstddef>
#include <cstdio>
#include <functional>
#include <memory>
#include <memory_resource>
#include <new>
#include <string>
#include <unordered_set>

template <class T>
struct FancyPtr {
    typedef T element_type;
    typedef T value_type;
    typedef T* raw_pointer;
    typedef std::ptrdiff_t difference_type;
    typedef std::random_access_iterator_tag iterator_category;
    typedef FancyPtr pointer;
    typedef T& reference;
    template <class U>
    using rebind = FancyPtr<U>;

    T* p;
    FancyPtr() : p(nullptr) {}
    FancyPtr(T* q) : p(q) {}
    template <class U>
    FancyPtr(const FancyPtr<U>& o) : p(static_cast<T*>(o.operator->())) {}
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

template <>
struct FancyPtr<void> {
    typedef void element_type;
    typedef void value_type;
    typedef void* raw_pointer;
    typedef std::ptrdiff_t difference_type;
    template <class U>
    using rebind = FancyPtr<U>;

    void* p;
    FancyPtr() : p(nullptr) {}
    FancyPtr(void* q) : p(q) {}
    template <class U>
    FancyPtr(const FancyPtr<U>& o) : p(static_cast<void*>(o.operator->())) {}
    void* operator->() const { return p; }
    explicit operator bool() const { return p != nullptr; }
    bool operator==(const FancyPtr& o) const { return p == o.p; }
    bool operator!=(const FancyPtr& o) const { return p != o.p; }
};

template <class T>
struct FancyAlloc {
    typedef T value_type;
    typedef FancyPtr<T> pointer;
    typedef FancyPtr<const T> const_pointer;
    typedef std::size_t size_type;
    typedef std::ptrdiff_t difference_type;
    template <class U>
    using rebind = FancyAlloc<U>;

    int id;
    explicit FancyAlloc(int i = 0) : id(i) {}
    FancyAlloc(const FancyAlloc& o) : id(o.id) {}
    template <class U>
    FancyAlloc(const FancyAlloc<U>& o) : id(o.id) {}
    pointer allocate(size_type n) {
        return pointer(static_cast<T*>(::operator new(n * sizeof(T))));
    }
    void deallocate(pointer q, size_type) { ::operator delete(q.operator->()); }
    size_type max_size() const { return 1024; }
    bool operator==(const FancyAlloc& o) const { return id == o.id; }
    bool operator!=(const FancyAlloc& o) const { return id != o.id; }
};

int main() {
    {
        typedef std::unordered_set<int, std::hash<int>, std::equal_to<int>, FancyAlloc<int> > FSet;
        FSet fs;
        fs.insert(1);
        fs.insert(2);
        fs.emplace(3);
        fs.insert(2);
        fs.rehash(32);
        fs.erase(2);
        std::printf("fancy=%d %d %d %d\n",
                    (int)fs.size(), (int)fs.count(1), (int)fs.count(2), (int)fs.count(3));
    }

    {
        char buf[8192];
        std::pmr::monotonic_buffer_resource mono(buf, sizeof(buf));
        std::pmr::unordered_set<std::string> ps(&mono);
        ps.insert("one");
        ps.insert("two");
        ps.insert("one");
        std::pmr::unordered_multiset<int> pms(&mono);
        pms.insert(1);
        pms.insert(1);
        pms.insert(2);

        typedef std::pmr::unordered_set<int> IntPmrSet;
        IntPmrSet a(&mono);
        IntPmrSet b(&mono);
        a.insert(7);
        IntPmrSet::node_type nh = a.extract(7);
        b.insert(static_cast<IntPmrSet::node_type&&>(nh));

        std::pmr::unordered_set<int> pool(std::pmr::new_delete_resource());
        pool.insert(9);

        std::printf("pmr=%d %d %d %d %d\n",
                    (int)(ps.size() == 2 && ps.get_allocator().resource() == &mono),
                    (int)(pms.size() == 3 && pms.count(1) == 2),
                    (int)(a.empty() && b.count(7) == 1),
                    (int)(pool.count(9) == 1),
                    (int)(ps.count("two") == 1));
    }
    return 0;
}
