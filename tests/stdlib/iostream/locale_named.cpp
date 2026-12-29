#include <locale>
#include <cstdio>
#include <stdexcept>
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
    return 0;
}
