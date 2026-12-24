struct S {
    int v;
};

bool operator<(const S& a, const S& b) {
    return a.v < b.v;
}

template <class T>
bool gt(const T& a, const T& b) {
    return a > b;
}

int main() {
    S a = {1};
    S b = {2};
    return gt(a, b) ? 1 : 0;
}
