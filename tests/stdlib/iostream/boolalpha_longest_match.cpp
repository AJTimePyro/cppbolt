// boolalpha extraction takes the longest match over truename and
// falsename, even when one name is a prefix of the other.
#include <iostream>
#include <sstream>
#include <locale>
#include <cstdio>
#include <string>

struct Names : std::numpunct<char> {
    std::string tru;
    std::string fal;
    explicit Names(const char* t, const char* f) : tru(t), fal(f) {}
protected:
    std::string do_truename() const override { return tru; }
    std::string do_falsename() const override { return fal; }
};

static void probe(std::locale& loc, const char* input) {
    std::istringstream is(input);
    is.imbue(loc);
    bool v = true;
    is >> std::boolalpha >> v;
    int fail = is.fail() ? 1 : 0;
    int eof = is.eof() ? 1 : 0;
    char c;
    std::string rest;
    while (is.get(c)) rest += c;
    std::printf("[%s] v=%d fail=%d eof=%d rest=[%s]\n", input, (int)v, fail, eof, rest.c_str());
}

int main() {
    {
        std::locale loc(std::locale::classic(), new Names("true", "truth"));
        probe(loc, "truth");
        probe(loc, "truthx");
        probe(loc, "true");
        probe(loc, "tru");
        probe(loc, "trux");
    }
    {
        std::locale loc(std::locale::classic(), new Names("tru", "truth"));
        probe(loc, "truth");
        probe(loc, "tru");
        probe(loc, "trux");
        probe(loc, "tr");
    }
    {
        std::locale loc(std::locale::classic(), new Names("yes", "yesterday"));
        probe(loc, "yes");
        probe(loc, "yesterday");
        probe(loc, "ye");
    }
    {
        std::locale classic = std::locale::classic();
        probe(classic, "true");
        probe(classic, "false");
        probe(classic, "fals");
        probe(classic, "x");
        probe(classic, "");
    }
    return 0;
}
