#include <cstdio>
#include <string>
#include <unordered_map>

typedef std::unordered_map<int, std::string> Map;

int main() {
    Map m;
    m[1] = "one";
    m[2] = "two";
    m[3] = "three";

    Map::node_type nh = m.extract(2);
    std::printf("extract=%d size=%d key=%d mapped=%s\n", (int)(bool)nh, (int)m.size(),
                nh.key(), nh.mapped().c_str());

    Map m2;
    Map::insert_return_type r = m2.insert(static_cast<Map::node_type&&>(nh));
    std::printf("insert=%d inserted=%d size=%d value=%s\n", (int)(r.position != m2.end()),
                (int)r.inserted, (int)m2.size(), m2.at(2).c_str());

    Map::node_type dup = m.extract(1);
    m2[1] = "ONE";
    Map::insert_return_type r2 = m2.insert(static_cast<Map::node_type&&>(dup));
    std::printf("dup-inserted=%d node=%d key=%d kept=%s\n", (int)r2.inserted,
                (int)(bool)r2.node, r2.node.key(), m2.at(1).c_str());

    Map m3;
    m3[3] = "THREE";
    m3[4] = "four";
    m2.merge(m3);
    std::printf("merge m2=%d m3=%d four=%s three=%s\n", (int)m2.size(), (int)m3.size(),
                m2.at(4).c_str(), m2.at(3).c_str());

    Map::node_type by_it = m.extract(m.begin());
    std::printf("by-it=%d size=%d\n", (int)(bool)by_it, (int)m.size());

    Map::node_type empty_handle;
    std::printf("empty=%d\n", (int)empty_handle.empty());
    return 0;
}
