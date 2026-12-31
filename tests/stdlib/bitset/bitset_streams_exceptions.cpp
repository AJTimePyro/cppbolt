#include <bitset>
#include <cstdio>
#include <functional>
#include <sstream>
#include <stdexcept>

int main() {
    std::bitset<12> in;
    std::istringstream iss("101010");
    iss >> in;
    std::printf("in=%s count=%d\n", in.to_string().c_str(), (int)in.count());
    std::ostringstream oss;
    oss << std::bitset<6>(0x2AULL);
    std::printf("out=[%s]\n", oss.str().c_str());
    std::printf("hash8=%d hash100=%d\n",
                (int)(std::hash<std::bitset<8>>()(std::bitset<8>(5ULL)) == std::hash<std::bitset<8>>()(std::bitset<8>(5ULL))),
                (int)(std::hash<std::bitset<100>>()(std::bitset<100>(0xFFULL)) != std::hash<std::bitset<100>>()(std::bitset<100>(0xFEULL))));
    try { std::bitset<4> x; x.set(4); std::printf("set=no-throw\n"); }
    catch (const std::out_of_range&) { std::printf("set=oor\n"); }
    try { std::bitset<4> x; (void)x.test(9); std::printf("test=no-throw\n"); }
    catch (const std::out_of_range&) { std::printf("test=oor\n"); }
    try { std::bitset<4> x; x.reset(4); std::printf("reset=no-throw\n"); }
    catch (const std::out_of_range&) { std::printf("reset=oor\n"); }
    try { std::bitset<4> x; x.flip(4); std::printf("flip=no-throw\n"); }
    catch (const std::out_of_range&) { std::printf("flip=oor\n"); }
    try { std::bitset<4> x("10x1"); std::printf("badstr=no-throw\n"); }
    catch (const std::invalid_argument&) { std::printf("badstr=ia\n"); }
    try { std::bitset<100> x; x.set(99); (void)x.to_ullong(); std::printf("ovf=no-throw\n"); }
    catch (const std::overflow_error&) { std::printf("ovf=ofe\n"); }
    try { std::string s = "abc"; std::bitset<3> x(s, 99); std::printf("pos=no-throw\n"); }
    catch (const std::out_of_range&) { std::printf("pos=oor\n"); }
    return 0;
}
