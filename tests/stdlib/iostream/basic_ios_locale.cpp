#include <iostream>
#include <cstdio>
struct MyIos : std::basic_ios<char> { MyIos(){ init(nullptr); } };
int main(){
    MyIos ios;
    std::basic_streambuf<char>* sb = nullptr;
    ios.rdbuf(sb);
    ios.fill(':');
    const std::ctype<char>& ct = std::use_facet<std::ctype<char> >(ios.getloc());
    bool sp = ct.is(std::ctype<char>::space, ' ');
    char w = ct.widen('a');
    char n = ct.narrow(ct.widen('b'), '?');
    bool hf = std::has_facet<std::ctype<char> >(ios.getloc());
    ios.exceptions(std::ios_base::failbit);
    bool threw = false;
    try { ios.setstate(std::ios_base::failbit); } catch (...) { threw = true; }
    ios.clear();
    ios.exceptions(std::ios_base::goodbit);
    printf("%d %d %d %d %c\n", (int)(ios.rdbuf()==nullptr), (int)(ios.fill()==':'), (int)sp, (int)hf, w);
    printf("%c %d\n", n, (int)threw);
    return 0;
}
