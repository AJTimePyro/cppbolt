#include <iostream>
#include <locale>

struct MyFacet : std::locale::facet {
    static std::locale::id id;
    explicit MyFacet(size_t refs = 0) : std::locale::facet(refs) {}
};
std::locale::id MyFacet::id;

struct MyFacet2 : std::locale::facet {
    static std::locale::id id;
    explicit MyFacet2(size_t refs = 0) : std::locale::facet(refs) {}
};
std::locale::id MyFacet2::id;

int main() {
    std::locale c = std::locale::classic();
    std::locale c2 = c;
    std::locale d;
    std::locale posix("POSIX");
    std::locale c_named("C");
    std::locale comb_same = c.combine<std::ctype<char>>(c);
    std::locale comb_other = c.combine<std::ctype<char>>(posix);
    std::locale comb_chain = comb_same.combine<std::numpunct<char>>(c);
    std::locale with_f1(c, new MyFacet());
    std::locale with_f1_copy = with_f1;
    std::locale with_f1_f2(with_f1, new MyFacet2());
    std::locale with_f2(c, new MyFacet2());
    std::locale with_f2_f1(with_f2, new MyFacet());
    std::locale with_null(c, (MyFacet*)nullptr);

    std::cout << "copy:" << (c2 == c) << "\n";
    std::cout << "default:" << (d == c) << "\n";
    std::cout << "posix:" << (posix == c) << "\n";
    std::cout << "c_named:" << (c_named == c) << "\n";
    std::cout << "comb_same:" << (comb_same == c) << "\n";
    std::cout << "comb_other_c:" << (comb_other == c) << "\n";
    std::cout << "comb_other_posix:" << (comb_other == posix) << "\n";
    std::cout << "comb_chain_prev:" << (comb_chain == comb_same) << "\n";
    std::cout << "comb_chain_c:" << (comb_chain == c) << "\n";
    std::cout << "facet_ctor:" << (with_f1 == c) << "\n";
    std::cout << "facet_copy:" << (with_f1_copy == with_f1) << "\n";
    std::cout << "facet_null:" << (with_null == c) << "\n";
    std::cout << "diff_order:" << (with_f1_f2 == with_f2_f1) << "\n";
    return 0;
}
