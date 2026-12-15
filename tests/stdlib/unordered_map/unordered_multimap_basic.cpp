#include <algorithm>
#include <cstdio>
#include <string>
#include <unordered_map>
#include <utility>
#include <vector>

struct CiHash {
    size_t operator()(const std::string& s) const { return std::hash<std::string>()(s); }
};

struct CiEq {
    bool operator()(const std::string& a, const std::string& b) const {
        if (a.size() != b.size())
            return false;
        for (size_t i = 0; i < a.size(); ++i) {
            char x = a[i];
            char y = b[i];
            if (x >= 'A' && x <= 'Z')
                x += 32;
            if (y >= 'A' && y <= 'Z')
                y += 32;
            if (x != y)
                return false;
        }
        return true;
    }
};

int main() {
    std::unordered_multimap<int, std::string> m;
    m.insert(std::make_pair(1, std::string("a")));
    m.insert(std::make_pair(1, std::string("b")));
    m.emplace(2, "c");
    m.insert(std::make_pair(2, std::string("d")));
    std::printf("size=%d counts=%d %d %d\n", (int)m.size(), (int)m.count(1), (int)m.count(2),
                (int)m.count(3));

    std::pair<std::unordered_multimap<int, std::string>::iterator,
              std::unordered_multimap<int, std::string>::iterator>
        range = m.equal_range(1);
    std::vector<std::string> group;
    for (std::unordered_multimap<int, std::string>::iterator it = range.first;
         it != range.second; ++it)
        group.push_back(it->second);
    std::sort(group.begin(), group.end());
    std::printf("group=%s,%s n=%d\n", group[0].c_str(), group[1].c_str(), (int)group.size());

    std::unordered_multimap<int, std::string>::size_type erased = m.erase(2);
    std::printf("erase2=%d size=%d\n", (int)erased, (int)m.size());

    std::unordered_multimap<int, std::string> a;
    a.insert(std::make_pair(1, std::string("x")));
    a.insert(std::make_pair(1, std::string("y")));
    a.insert(std::make_pair(2, std::string("z")));
    std::unordered_multimap<int, std::string> b;
    b.insert(std::make_pair(2, std::string("z")));
    b.insert(std::make_pair(1, std::string("y")));
    b.insert(std::make_pair(1, std::string("x")));
    std::printf("eq=%d\n", (int)(a == b));
    b.insert(std::make_pair(1, std::string("w")));
    std::printf("group-size-eq=%d\n", (int)(a == b));

    typedef std::unordered_multimap<std::string, int, CiHash, CiEq> CiMap;
    CiMap ci1;
    ci1.insert(std::make_pair(std::string("A"), 1));
    CiMap ci2;
    ci2.insert(std::make_pair(std::string("a"), 2));
    std::printf("ci-eq=%d\n", (int)(ci1 == ci2));

    std::unordered_multimap<int, std::string> dst;
    dst.insert(std::make_pair(1, std::string("keep")));
    std::unordered_multimap<int, std::string> src;
    src.insert(std::make_pair(1, std::string("stays")));
    src.insert(std::make_pair(3, std::string("moves")));
    dst.merge(src);
    std::printf("merge dst=%d src=%d moved=%s\n", (int)dst.size(), (int)src.size(),
                dst.find(3)->second.c_str());

    std::unordered_map<int, std::string> um1;
    um1[1] = "keep";
    std::unordered_map<int, std::string> um2;
    um2[1] = "stays";
    um2[3] = "moves";
    um1.merge(um2);
    std::printf("map-merge %d %d %s\n", (int)um1.size(), (int)um2.size(),
                um2.find(1)->second.c_str());

    std::unordered_map<int, std::string> mp;
    mp[5] = "five";
    std::unordered_map<int, std::string>::node_type nh = mp.extract(5);
    std::unordered_multimap<int, std::string> mm;
    mm.insert(static_cast<std::unordered_map<int, std::string>::node_type&&>(nh));
    std::printf("cross=%d %s\n", (int)mm.count(5), mm.find(5)->second.c_str());

    std::unordered_multimap<int, std::string>::node_type back = mm.extract(5);
    mp.insert(static_cast<std::unordered_multimap<int, std::string>::node_type&&>(back));
    std::printf("back=%d %s\n", (int)mp.count(5), mp.at(5).c_str());
    return 0;
}
