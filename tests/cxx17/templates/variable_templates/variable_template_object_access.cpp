template<class T> struct Owner {
    template<class U> static constexpr U value = 1;
    template<class U> static inline U mut_val = 2;
};

struct Derived : Owner<int> {};
struct Plain { int value; };

int calls = 0;
Owner<int> make() { ++calls; return Owner<int>{}; }
Owner<int>* make_ptr(Owner<int>& o) { ++calls; return &o; }

template<class T, class U> int get_in_template(Owner<T> o) {
    return o.template value<U>;
}

int main() {
    Owner<int> obj;
    const Owner<int> cobj{};
    Derived der;
    Plain p{0};
    int other = 3;
    static_assert(obj.value<int> == 1);
    static_assert(sizeof(make().value<short>) == sizeof(short));
    static_assert(noexcept(obj.value<int>));
    static_assert(!noexcept(make().value<int>));
    int& r = cobj.mut_val<int>;
    r = 7;
    if (make().value<int> != 1 || calls != 1) return 1;
    if (make_ptr(obj)->mut_val<int> != 7 || calls != 2) return 2;
    if (der.value<int> != 1) return 3;
    if (get_in_template<int, int>(obj) != 1) return 4;
    if (!(p.value < 1 && other > 2)) return 5;
    return 0;
}
