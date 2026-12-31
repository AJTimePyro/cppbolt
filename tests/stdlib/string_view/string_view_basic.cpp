#include <cstdio>
#include <stdexcept>
#include <iostream>
#include <string>
#include <string_view>

static void line(const char* label, std::string_view v) {
    std::printf("%s=[", label);
    for (std::string_view::size_type i = 0; i < v.size(); ++i) std::printf("%c", v[i]);
    std::printf("] size=%d\n", (int)v.size());
}

int main() {
    std::string_view empty;
    std::printf("empty=%d,%d,%d\n", (int)empty.size(), (int)empty.empty(),
                (int)(empty.data() == nullptr));

    std::string_view sv("hello world");
    std::printf("sv=%d,%d,%c,%c\n", (int)sv.size(), (int)sv.length(), sv.front(), sv.back());
    line("sub", sv.substr(6));
    line("sub2", sv.substr(6, 3));
    line("sub3", sv.substr(0, 100));

    std::string_view mod = sv;
    mod.remove_prefix(6);
    line("prefix", mod);
    mod.remove_suffix(4);
    line("suffix", mod);

    // compare returns an unspecified magnitude, only its sign is specified.
    std::printf("cmp=%d,%d,%d\n", (int)(sv.compare("hello world") == 0),
                (int)(sv.compare("hello") > 0), (int)(sv.compare("z") < 0));

    std::printf("find=%d,%d,%d,%d\n", (int)sv.find("world"), (int)sv.find('o'),
                (int)sv.find("xyz"), (int)sv.find('o', 5));
    std::printf("rfind=%d,%d,%d\n", (int)sv.rfind('o'), (int)sv.rfind("l"), (int)sv.rfind('z'));
    std::printf("of=%d,%d,%d,%d\n", (int)sv.find_first_of("ow"), (int)sv.find_last_of("ow"),
                (int)sv.find_first_not_of("hel"), (int)sv.find_last_not_of("dl"));

    std::printf("ops=%d,%d,%d,%d,%d,%d\n", sv == std::string_view("hello world"), sv != "x",
                sv < "z", "a" < sv, sv >= "hello world", "hello world" <= sv);

    char buf[6] = {0};
    std::string_view::size_type copied = sv.copy(buf, 5, 6);
    std::printf("copy=%d,%s\n", (int)copied, buf);

    int count = 0;
    for (std::string_view::const_iterator it = sv.begin(); it != sv.end(); ++it) ++count;
    std::printf("iter=%d\n", count);

    std::cout << sv << "\n";

    std::string s = std::string(sv);
    std::string s2(sv);
    std::string s3;
    s3 = sv;
    std::string_view back = s3.operator std::string_view();
    std::printf("string=%s,%s,%s,%d\n", s.c_str(), s2.c_str(), s3.c_str(), (int)back.size());
}
