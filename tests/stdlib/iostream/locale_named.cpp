#include <locale>
#include <cstdio>
#include <cwchar>
#include <stdexcept>
struct SemiPunct : std::numpunct<char> {
protected:
    char do_decimal_point() const override { return ';'; }
};
int main(){
    std::locale c1("C");
    std::locale po("POSIX");
    printf("C_eq=%d POSIX_eq=%d name_ok=%d\n", (int)(c1 == std::locale::classic()), (int)(po == std::locale::classic()), (int)std::has_facet<std::numpunct<char>>(c1));
    printf("dec=%c thou=%c grp_len=%zu true=%s false=%s\n",
        std::use_facet<std::numpunct<char>>(c1).decimal_point(),
        std::use_facet<std::numpunct<char>>(c1).thousands_sep(),
        std::use_facet<std::numpunct<char>>(c1).grouping().size(),
        std::use_facet<std::numpunct<char>>(c1).truename().c_str(),
        std::use_facet<std::numpunct<char>>(c1).falsename().c_str());
    printf("wdec_len=%d\n", (int)std::use_facet<std::numpunct<wchar_t>>(c1).decimal_point());
    try { std::locale bad("en_US.UTF-8"); printf("bogus=no-throw\n"); }
    catch (const std::runtime_error&) { printf("bogus=throws\n"); }
    try { std::locale bad2(std::string("fr_FR")); printf("bogus2=no-throw\n"); }
    catch (const std::runtime_error&) { printf("bogus2=throws\n"); }
    std::locale combined = std::locale::classic().combine<std::numpunct<char>>(std::locale::classic());
    printf("combined_has=%d\n", (int)std::has_facet<std::numpunct<char>>(combined));
    std::locale env("");
    std::locale copy = po;
    std::locale facet_loc(std::locale::classic(), new std::numpunct<char>);
    printf("names C=%s POSIX=%s classic=%s env=%s copy=%s combined=%s facet=%s monetary_eq=%d\n",
        c1.name().c_str(), po.name().c_str(), std::locale::classic().name().c_str(),
        env.name().c_str(), copy.name().c_str(), combined.name().c_str(), facet_loc.name().c_str(),
        (int)(std::locale::monetary == std::locale::money));
    printf("facets collate=%d collate_w=%d numget=%d numput=%d moneypunct=%d moneyget=%d moneyput=%d timeget=%d timeput=%d messages=%d codecvt=%d ctype16=%d ctype32=%d\n",
        (int)std::has_facet<std::collate<char>>(c1), (int)std::has_facet<std::collate<wchar_t>>(c1),
        (int)std::has_facet<std::num_get<char>>(c1), (int)std::has_facet<std::num_put<char>>(c1),
        (int)std::has_facet<std::moneypunct<char>>(c1), (int)std::has_facet<std::money_get<char>>(c1),
        (int)std::has_facet<std::money_put<char>>(c1), (int)std::has_facet<std::time_get<char>>(c1),
        (int)std::has_facet<std::time_put<char>>(c1), (int)std::has_facet<std::messages<char>>(c1),
        (int)std::has_facet<std::codecvt<char, char, std::mbstate_t>>(c1),
        (int)std::has_facet<std::ctype<char16_t>>(c1), (int)std::has_facet<std::ctype<char32_t>>(c1));
    try { (void)std::use_facet<std::num_get<char>>(c1); printf("numget=no-throw\n"); }
    catch (const std::runtime_error&) { printf("numget=throws\n"); }
    const std::collate<char>& col = std::use_facet<std::collate<char>>(c1);
    printf("collate cmp=%d cmp_eq=%d transform=%s call_lt=%d call_gt=%d\n",
        col.compare("a", "a" + 1, "b", "b" + 1), col.compare("a", "a" + 1, "a", "a" + 1),
        col.transform("ab", "ab" + 2).c_str(),
        (int)(c1(std::string("a"), std::string("b"))), (int)(c1(std::string("b"), std::string("a"))));
    std::locale base_semi(std::locale::classic(), new SemiPunct);
    std::locale numeric_replaced(base_semi, std::locale::classic(), std::locale::numeric);
    std::locale ctype_only(base_semi, std::locale::classic(), std::locale::ctype);
    std::locale named3(std::locale::classic(), "C", std::locale::all);
    printf("3arg numeric_dec=%c ctype_dec=%c named3_name=%s named3_collate=%d named3_num=%d\n",
        std::use_facet<std::numpunct<char>>(numeric_replaced).decimal_point(),
        std::use_facet<std::numpunct<char>>(ctype_only).decimal_point(),
        named3.name().c_str(), (int)std::has_facet<std::collate<char>>(named3),
        (int)std::has_facet<std::numpunct<char>>(named3));
    // Synthesized names, per libc++ build_name (fetched src/locale.cpp,
    // llvmorg-23.1.5; compiled libc++ unavailable): base name survives
    // when both sides agree or cat==none, "*" otherwise.
    std::locale n_diff_string(std::locale::classic(), "POSIX", std::locale::ctype);
    std::locale n_none(std::locale::classic(), "POSIX", std::locale::none);
    std::locale n_agree_loc(po, std::locale("POSIX"), std::locale::ctype);
    std::locale n_diff_loc(po, std::locale::classic(), std::locale::ctype);
    std::locale n_star_base(facet_loc, std::locale::classic(), std::locale::ctype);
    std::locale n_star_add(std::locale::classic(), facet_loc, std::locale::ctype);
    printf("synnames diff_str=%s none=%s agree_loc=%s diff_loc=%s star_base=%s star_add=%s\n",
        n_diff_string.name().c_str(), n_none.name().c_str(), n_agree_loc.name().c_str(),
        n_diff_loc.name().c_str(), n_star_base.name().c_str(), n_star_add.name().c_str());
    return 0;
}
