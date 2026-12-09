#include <deque>

struct S {
    int x;
    S(int v = 0) : x(v) {}
};

int main() {
    std::deque<S> d;
    d.push_back(S(1));
    std::deque<S>::const_iterator cit = d.begin();
    cit->x = 99;
    return 0;
}
