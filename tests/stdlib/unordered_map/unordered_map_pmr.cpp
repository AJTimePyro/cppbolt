#include <cstdio>
#include <memory_resource>
#include <string>
#include <unordered_map>

int main() {
    char buf[8192];
    std::pmr::monotonic_buffer_resource mono(buf, sizeof(buf));

    std::pmr::unordered_map<int, std::string> m(&mono);
    for (int i = 0; i < 40; i++)
        m[i] = std::string("v");
    int found = 0;
    for (int i = 0; i < 40; i++)
        if (m.find(i) != m.end())
            found++;
    m.try_emplace(100, "hundred");
    std::printf("size=%d found=%d hundred=%s resource=%d\n", (int)m.size(), found,
                m.at(100).c_str(), (int)(m.get_allocator().resource() == &mono));

    std::pmr::unordered_multimap<int, int> mm(&mono);
    mm.insert(std::make_pair(1, 2));
    mm.insert(std::make_pair(1, 3));
    std::printf("multi size=%d count=%d\n", (int)mm.size(), (int)mm.count(1));

    std::pmr::unordered_map<int, int> pool_map(std::pmr::new_delete_resource());
    pool_map[1] = 10;
    std::printf("pool=%d\n", pool_map.at(1));

    typedef std::pmr::unordered_map<int, int> IntMap;
    IntMap a(&mono);
    IntMap b(&mono);
    a[7] = 70;
    IntMap::node_type nh = a.extract(7);
    b.insert(static_cast<IntMap::node_type&&>(nh));
    std::printf("node=%d\n", b.at(7));
    return 0;
}
