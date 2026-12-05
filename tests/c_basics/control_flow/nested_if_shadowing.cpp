#include <cstdio>
int main(){
    int x = 1;
    int r = 0;
    if (true)
        if (false) r = 10;
        else { int x = 2; r = x; }
    else { int x = 3; r = x; }
    std::printf("%d %d\n", r, x);
    return 0;
}
