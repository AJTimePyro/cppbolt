#include <cstdio>
#include <type_traits>

int g_copy_calls = 0;
int g_tmpl_calls = 0;

template <class T>
struct Ptr {
    T* p;
    Ptr(T* x) : p(x) {}
    Ptr(const Ptr& o) : p(o.p) { g_copy_calls += 1; }
    template <class U, class = typename std::enable_if<
        std::is_same<T, U>::value || std::is_same<T, const U>::value
    >::type>
    Ptr(const Ptr<U>& o) : p(o.p) { g_tmpl_calls += 1; }
};

template <class T>
struct ExplicitPtr {
    T* p;
    ExplicitPtr(T* x) : p(x) {}
    template <class U>
    explicit ExplicitPtr(const ExplicitPtr<U>& o) : p(o.p) {}
};

int pick_overload(Ptr<const int> p) { return *p.p + 1; }
int pick_overload(int x) { return x + 100; }

void take_val(Ptr<const int> x) { std::printf("%d ", *x.p); }
void take_ref(const Ptr<const int>& x) { std::printf("%d ", *x.p); }
Ptr<const int> ret_val(Ptr<int> x) { return x; }

int main() {
    int v = 42;
    Ptr<int> q(&v);
    Ptr<const int> p1 = q;
    Ptr<const int> p2(q);
    Ptr<int> p3 = q;
    Ptr<const int> p4 = {q};
    ExplicitPtr<int> eq(&v);
    ExplicitPtr<const int> ep(eq);
    std::printf("%d %d %d %d %d ", *p1.p, *p2.p, *p3.p, *p4.p, *ep.p);
    take_val(q);
    take_ref(q);
    Ptr<const int> p5 = ret_val(q);
    std::printf("%d %d %d %d %d\n", *p5.p, pick_overload(q), pick_overload(5), g_copy_calls > 0 ? 1 : 0, g_tmpl_calls >= 6 ? 1 : 0);
    return 0;
}
