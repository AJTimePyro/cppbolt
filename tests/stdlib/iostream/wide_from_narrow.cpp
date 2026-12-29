#include <cstdio>
#include <sstream>
#include <string>

int main() {
    std::wostringstream wo;
    wo << "hello";
    std::string narrow = "narrow";
    wo << narrow.c_str();
    wo << 42;
    std::wstring ws = wo.str();
    std::printf("len=%d eq=%d\n", (int)ws.size(), (int)(ws == L"hellonarrow42"));

    std::wostringstream wo2;
    wo2 << 'x' << "y" << 7;
    std::printf("mixed_len=%d mixed_eq=%d\n", (int)wo2.str().size(),
                (int)(wo2.str() == L"xy7"));

    const char* np = nullptr;
    std::wostringstream wo3;
    wo3 << np;
    std::printf("null_bad=%d null_len=%d\n", (int)wo3.bad(),
                (int)wo3.str().size());

    std::basic_ostringstream<char16_t> uo;
    uo << "hi";
    std::printf("u16_len=%d\n", (int)uo.str().size());

    std::ostringstream o;
    o << "x" << 7 << 'c';
    std::printf("narrow=%s\n", o.str().c_str());
    return 0;
}
