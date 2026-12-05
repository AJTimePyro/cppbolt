template <class T>
struct ExplicitPtr {
    T* p;
    ExplicitPtr(T* x) : p(x) {}
    template <class U>
    explicit ExplicitPtr(const ExplicitPtr<U>& o) : p(o.p) {}
};

int main() {
    int v = 1;
    ExplicitPtr<int> eq(&v);
    ExplicitPtr<const int> ep = eq;
    return 0;
}
