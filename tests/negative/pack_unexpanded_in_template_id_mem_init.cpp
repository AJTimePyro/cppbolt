template <class... A> struct Tup {
    static const int n = 0;
};

struct Holder {
    int v;
    Holder(int x) : v(x) {}
};

template <class... A> struct Bad {
    Holder h;
    Bad() : h(0 + Tup<A>::n) {}
};

int main() {
    Bad<int> b;
    return 0;
}
