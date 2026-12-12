#include <cstdio>
#include <string>
#include <unordered_map>

int main() {
    std::unordered_map<int, int> m;
    m.insert(std::pair<const int, int>(1, 10));
    m.emplace(2, 20);
    m[3] = 30;
    m.insert(m.begin(), std::pair<const int, int>(4, 40));
    std::pair<const int, int> extra[2] = {std::pair<const int, int>(5, 50),
                                         std::pair<const int, int>(6, 60)};
    m.insert(extra, extra + 2);
    m.insert({std::pair<const int, int>(7, 70), std::pair<const int, int>(8, 80)});

    int sum = 0;
    for (std::unordered_map<int, int>::iterator it = m.begin(); it != m.end(); ++it) {
        sum += it->first * 100 + it->second;
    }
    std::printf("size=%d sum=%d\n", (int)m.size(), sum);
    std::printf("find=%d %d count=%d at=%d\n", m.find(2) != m.end(), m.find(2)->second,
                (int)m.count(1), m.at(3));

    std::pair<std::unordered_map<int, int>::iterator, std::unordered_map<int, int>::iterator> range =
        m.equal_range(3);
    std::printf("range=%d\n", range.first != range.second);

    int buckets = (int)m.bucket_count();
    m.rehash(1);
    m.reserve(100);
    std::printf("rebucketed=%d bucket_ok=%d\n", (int)m.bucket_count() >= buckets,
                (int)m.bucket(1) < (int)m.bucket_count());
    std::printf("load=%d mlf=%d\n", m.load_factor() > 0.0f, m.max_load_factor() == 1.0f);
    m.max_load_factor(0.5f);
    std::printf("mlf=%d\n", m.max_load_factor() == 0.5f);

    int local_keys = 0;
    for (std::unordered_map<int, int>::size_type n = 0; n < m.bucket_count(); ++n) {
        for (std::unordered_map<int, int>::local_iterator it = m.begin(n); it != m.end(n); ++it) {
            local_keys += it->first;
        }
    }
    std::printf("local_keys=%d\n", local_keys);

    m.erase(m.begin());
    m.erase(2);
    m.erase(m.begin(), m.end());
    std::printf("cleared=%d empty=%d\n", (int)m.size(), (int)m.empty());

    std::unordered_map<int, int> a;
    a[1] = 1;
    std::unordered_map<int, int> b;
    b[1] = 1;
    b[2] = 2;
    std::printf("eq=%d %d\n", a == b, a != b);
    a.swap(b);
    swap(a, b);
    std::printf("swap=%d\n", a.size() == 1 && b.size() == 2);

    std::unordered_map<int, int> copy(a);
    std::unordered_map<int, int> assigned;
    assigned = copy;
    std::unordered_map<int, int> moved(static_cast<std::unordered_map<int, int>&&>(assigned));
    std::printf("copies=%d %d %d\n", copy == a, assigned == a, moved == a);

    std::unordered_map<std::string, int> names;
    names[std::string("one")] = 1;
    std::printf("string=%d hash=%d eq=%d\n", names.at(std::string("one")),
                names.hash_function()(std::string("one")) == names.hash_function()(std::string("one")),
                names.key_eq()(std::string("one"), std::string("one")));
    return 0;
}
