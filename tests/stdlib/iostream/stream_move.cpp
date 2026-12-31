#include <cstdio>
#include <sstream>
#include <string>
#include <type_traits>

static_assert(!std::is_copy_constructible<std::ostringstream>::value, "copy");
static_assert(!std::is_copy_assignable<std::ostringstream>::value, "copy");
static_assert(std::is_move_constructible<std::ostringstream>::value, "move");
static_assert(std::is_move_assignable<std::ostringstream>::value, "move");
static_assert(!std::is_copy_constructible<std::istringstream>::value, "copy");
static_assert(!std::is_copy_assignable<std::istringstream>::value, "copy");
static_assert(std::is_move_constructible<std::istringstream>::value, "move");
static_assert(std::is_move_assignable<std::istringstream>::value, "move");
static_assert(!std::is_copy_constructible<std::stringstream>::value, "copy");
static_assert(!std::is_copy_assignable<std::stringstream>::value, "copy");
static_assert(std::is_move_constructible<std::stringstream>::value, "move");
static_assert(std::is_move_assignable<std::stringstream>::value, "move");
static_assert(!std::is_copy_constructible<std::ios_base>::value, "copy");
static_assert(!std::is_copy_constructible<std::basic_ios<char> >::value, "copy");
static_assert(!std::is_copy_constructible<std::istream>::value, "copy");
static_assert(!std::is_copy_constructible<std::ostream>::value, "copy");

int main() {
    std::ostringstream a;
    a << "hi";
    a.width(9);
    a.precision(3);
    a.fill('*');
    std::ostringstream b(std::move(a));
    std::printf("b=%s w=%d p=%d fill=%d a_good=%d a_rdbuf=%d\n", b.str().c_str(),
                b.width(), b.precision(), (int)b.fill(), (int)a.good(),
                (int)(a.rdbuf() != nullptr));
    a << "reused";
    std::printf("a_after=%s a_good=%d\n", a.str().c_str(), (int)a.good());

    std::ostringstream c;
    c << "preset";
    c = std::move(b);
    c << "-more";
    std::printf("c=%s b_good=%d\n", c.str().c_str(), (int)b.good());

    std::istringstream is("42 x");
    std::istringstream is2(std::move(is));
    int v = 0;
    is2 >> v;
    std::printf("v=%d is_good=%d is_str_empty=%d\n", v, (int)is.good(),
                (int)is.str().empty());

    std::stringstream ss;
    ss << "abcdef";
    std::stringstream ss2(std::move(ss));
    char buf[16] = {};
    ss2.getline(buf, sizeof(buf));
    static_cast<std::ios_base&>(ss2).clear();
    ss2 << "!";
    std::printf("ss2=%s ss2_after=%s\n", buf, ss2.str().c_str());

    std::ostringstream self_o;
    self_o << "self";
    self_o = std::move(self_o);
    std::istringstream self_i("hello world");
    std::string w;
    self_i >> w;
    self_i = std::move(self_i);
    std::string w2;
    self_i >> w2;
    std::printf("self_o=%s self_i=%s\n", self_o.str().c_str(), w2.c_str());

    std::ostringstream x;
    x << "X";
    std::ostringstream y;
    y << "Y";
    x.swap(y);
    std::printf("swap x=%s y=%s\n", x.str().c_str(), y.str().c_str());

    std::stringstream s1;
    s1 << "one";
    std::stringstream s2;
    s2 << "two";
    s1.swap(s2);
    std::printf("sswap s1=%s s2=%s\n", s1.str().c_str(), s2.str().c_str());
    s1 << "!";
    std::printf("sswap_after s1=%s\n", s1.str().c_str());

    std::istringstream ia("7");
    std::istringstream ib("8");
    ia.swap(ib);
    int ia_v = 0;
    ia >> ia_v;
    std::printf("iswap=%d\n", ia_v);

    return 0;
}
