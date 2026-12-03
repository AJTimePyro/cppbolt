#include <cstdio>
struct S {
    int v; S(int x):v(x){}
    int get() & { return v + 1; }
    int get() && { return v + 2; }
};
int main(){
    S s(10);
    std::printf("%d %d\n", s.get(), S(10).get());
    return 0;
}
