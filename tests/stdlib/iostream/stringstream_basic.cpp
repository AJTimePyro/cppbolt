#include <sstream>
#include <string>
#include <cstdio>

int main() {
    std::istringstream iss("42 hello");
    int n = 0;
    std::string w;
    iss >> n >> w;
    std::ostringstream oss;
    oss << "n=" << n << " w=" << w;
    std::printf("%d %s [%s]\n", n, w.c_str(), oss.str().c_str());

    std::stringstream ss("abc");
    char c = 0;
    ss.get(c);
    ss.putback('X');
    ss.get(c);
    std::string rest;
    ss.seekg(0);
    ss >> rest;
    std::printf("c=%c rest=[%s]\n", c, rest.c_str());

    std::ostringstream out;
    out << "value=" << 3.5;
    std::printf("[%s] len=%d\n", out.str().c_str(), (int)out.str().size());

    std::istringstream parts("one two three");
    std::string a, b, cc;
    parts >> a >> b >> cc;
    std::printf("%s %s %s\n", a.c_str(), b.c_str(), cc.c_str());
    return 0;
}
