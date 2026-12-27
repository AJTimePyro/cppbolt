#include <iosfwd>
#include <ios>
#include <istream>
#include <ostream>
#include <iostream>
#include <cstdio>

struct MemBuf : std::basic_streambuf<char> {
    char out[4];
    int outn;
    MemBuf() : outn(0) {}
protected:
    int overflow(int c) override {
        if (traits_type::eq_int_type(c, traits_type::eof())) return traits_type::not_eof(c);
        out[outn++] = traits_type::to_char_type(c);
        return c;
    }
};

int main() {
    MemBuf mb;
    std::basic_ostream<char> out(&mb);
    out.put('O');
    out.flush();
    std::ios_base* base = &out;
    base->setf(std::ios_base::unitbuf);
    std::basic_streambuf<char>* sb = std::cin.rdbuf();
    printf("%c %d %d\n", mb.out[0], (int)(sb != nullptr), (int)out.good());
    return 0;
}
