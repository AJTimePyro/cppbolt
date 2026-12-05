#include <cstdio>
int main(){
    int a = 1 ? 2 : 3 ? 4 : 5;
    int b = 0 ? 1 : 1 ? 2 : 3;
    int c = 0 ? 1 : 0 ? 2 : 3;
    std::printf("%d %d %d\n", a, b, c);
    return 0;
}
