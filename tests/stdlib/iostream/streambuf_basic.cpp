#include <iostream>
#include <cstdio>
#include <cstring>

struct MemBuf : std::basic_streambuf<char> {
    char in[8];
    char out[8];
    int outn;
    MemBuf(const char* s) : outn(0) {
        int n = (int)strlen(s);
        for (int i = 0; i < n; ++i) in[i] = s[i];
        setg(in, in, in + n);
    }
protected:
    int overflow(int c) override {
        if (traits_type::eq_int_type(c, traits_type::eof())) return traits_type::not_eof(c);
        out[outn++] = traits_type::to_char_type(c);
        return c;
    }
};

int main() {
    MemBuf mb("hello");
    char buf[16];
    int a = mb.sgetc();
    int b = mb.sbumpc();
    int c = mb.sgetc();
    int d = mb.sungetc();
    mb.sputc('X');
    mb.sputn("YZ", 2);
    int avail_after_unget = (int)mb.in_avail();
    std::streamsize got = mb.sgetn(buf, 3);
    buf[got] = 0;
    int avail_end = (int)mb.in_avail();
    std::printf("%d %d %d %d %d %s %d %d %d %d\n",
        a, b, c, d, avail_after_unget, buf, (int)mb.outn, mb.out[0], mb.out[1], avail_end);
    return 0;
}
