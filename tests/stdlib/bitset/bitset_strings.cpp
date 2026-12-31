#include <bitset>
#include <cstdio>
#include <string>

int main() {
    std::bitset<12> a("101010");
    std::printf("a=%s\n", a.to_string().c_str());
    std::string s = "xx101yy";
    std::bitset<3> b(s, 2, 3);
    std::printf("b=%s\n", b.to_string().c_str());
    std::bitset<5> trunc("111111111");
    std::printf("trunc=%s\n", trunc.to_string().c_str());
    std::bitset<5> empty("");
    std::printf("empty=%s\n", empty.to_string().c_str());
    std::wstring ws = std::bitset<4>(9ULL).to_string<wchar_t>();
    std::printf("ws len=%zu codes=%d %d %d %d\n", ws.size(), (int)ws[0], (int)ws[1], (int)ws[2], (int)ws[3]);
    std::bitset<4> fromwide(L"1011");
    std::printf("fromwide=%s val=%lu\n", fromwide.to_string().c_str(), fromwide.to_ulong());
    std::u16string u16 = std::bitset<4>(9ULL).to_string<char16_t>();
    std::printf("u16 len=%zu c1=%d\n", u16.size(), (int)u16[1]);
    std::printf("custom=%s\n", std::bitset<4>(10ULL).to_string('x', 'y').c_str());
    return 0;
}
