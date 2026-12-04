template <class T>
struct PrivPtr {
    T* p;
    PrivPtr(T* x) : p(x) {}
private:
    template <class U>
    PrivPtr(const PrivPtr<U>& o) : p(o.p) {}
};

int main() {
    int v = 1;
    PrivPtr<int> q(&v);
    PrivPtr<const int> p = q;
    return 0;
}
