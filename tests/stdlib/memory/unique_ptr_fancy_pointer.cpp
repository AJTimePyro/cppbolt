#include <cstdio>
#include <memory>

template <class T>
struct FancyPtr {
    T* p;
    FancyPtr() : p(nullptr) {}
    FancyPtr(T* q) : p(q) {}
    T& operator*() const { return *p; }
    T* operator->() const { return p; }
    explicit operator bool() const { return p != nullptr; }
    bool operator==(const FancyPtr& o) const { return p == o.p; }
    bool operator!=(const FancyPtr& o) const { return p != o.p; }
    bool operator!=(T* o) const { return p != o; }
};

struct FancyDeleter {
    typedef FancyPtr<int> pointer;
    void operator()(pointer q) const { delete q.operator->(); }
};

int main() {
    std::unique_ptr<int, FancyDeleter> p(new int(7));
    // operator-> returns the deleter's pointer type, not int*.
    FancyPtr<int> q = p.operator->();
    std::printf("v %d\n", *q);
    *p = 9;
    std::printf("v2 %d\n", *p);
    std::printf("get %d\n", *p.get());
}
