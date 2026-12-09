use crate::common;

use common::run;

#[test]
fn constructors_modifiers_and_iterators() -> Result<(), String> {
    let out = run(
        r#"
#include <deque>
#include <cstdio>

int main() {
    std::deque<int> d(3, 5);
    d.push_front(1);
    d.push_back(9);
    d.emplace_front(0);
    d.emplace_back(10);
    d.insert(d.begin() + 3, 7);
    d.erase(d.begin() + 2);
    int sum = 0;
    for (std::deque<int>::iterator it = d.begin(); it != d.end(); ++it) sum += *it;
    std::printf("size=%d front=%d back=%d sum=%d\n", (int)d.size(), d.front(), d.back(), sum);
    return 0;
}
"#,
    )?;
    assert_eq!(out, "size=7 front=0 back=10 sum=37\n");
    Ok(())
}

#[test]
fn spans_blocks_for_large_elements() -> Result<(), String> {
    let out = run(
        r#"
#include <deque>
#include <cstdio>

struct Big {
    int v;
    char pad[60];
    Big(int x = 0) : v(x) { pad[0] = 0; }
};

int main() {
    std::deque<Big> d;
    for (int i = 0; i < 100; ++i) d.push_back(Big(i));
    for (int i = 0; i < 50; ++i) d.push_front(Big(-i));
    int check = d[0].v + d[50].v + d[149].v;
    std::printf("size=%d check=%d\n", (int)d.size(), check);
    return 0;
}
"#,
    )?;
    assert_eq!(out, "size=150 check=50\n");
    Ok(())
}

#[test]
fn at_reports_out_of_range() -> Result<(), String> {
    let out = run(
        r#"
#include <deque>
#include <cstdio>
#include <stdexcept>

int main() {
    std::deque<int> d(2, 1);
    try {
        (void)d.at(2);
        std::printf("no throw\n");
    } catch (const std::out_of_range&) {
        std::printf("caught\n");
    }
    return 0;
}
"#,
    )?;
    assert_eq!(out, "caught\n");
    Ok(())
}
