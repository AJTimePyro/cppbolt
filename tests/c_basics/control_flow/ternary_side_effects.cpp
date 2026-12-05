#include <cstdio>
int g = 0;
int f(int v){ g += v; return v; }
int main(){
    int r = (true ? f(1) : f(2));
    int s = (false ? f(10) : f(20));
    std::printf("%d %d %d\n", r, s, g);
    return 0;
}
