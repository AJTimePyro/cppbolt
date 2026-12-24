//! `<unordered_set>` runtime, exception-safety, and compile-fail tests.

use crate::common;

#[test]
fn unordered_set_basic() -> Result<(), String> {
    let out = common::run(include_str!("unordered_set/unordered_set_basic.cpp"))?;
    assert_eq!(out, include_str!("unordered_set/unordered_set_basic.expected"));
    Ok(())
}

#[test]
fn unordered_set_keys() -> Result<(), String> {
    let out = common::run(include_str!("unordered_set/unordered_set_keys.cpp"))?;
    assert_eq!(out, include_str!("unordered_set/unordered_set_keys.expected"));
    Ok(())
}

#[test]
fn unordered_multiset_basic() -> Result<(), String> {
    let out = common::run(include_str!("unordered_set/unordered_multiset_basic.cpp"))?;
    assert_eq!(
        out,
        include_str!("unordered_set/unordered_multiset_basic.expected")
    );
    Ok(())
}

#[test]
fn unordered_set_node_handle() -> Result<(), String> {
    let out = common::run(include_str!("unordered_set/unordered_set_node_handle.cpp"))?;
    assert_eq!(
        out,
        include_str!("unordered_set/unordered_set_node_handle.expected")
    );
    Ok(())
}

#[test]
fn unordered_set_allocators() -> Result<(), String> {
    let out = common::run(include_str!("unordered_set/unordered_set_allocators.cpp"))?;
    assert_eq!(
        out,
        include_str!("unordered_set/unordered_set_allocators.expected")
    );
    Ok(())
}

#[test]
fn unordered_set_fancy_pmr() -> Result<(), String> {
    let out = common::run(include_str!("unordered_set/unordered_set_fancy_pmr.cpp"))?;
    assert_eq!(
        out,
        include_str!("unordered_set/unordered_set_fancy_pmr.expected")
    );
    Ok(())
}

#[test]
fn unordered_set_alignment() -> Result<(), String> {
    let out = common::run(include_str!("unordered_set/unordered_set_alignment.cpp"))?;
    assert_eq!(
        out,
        include_str!("unordered_set/unordered_set_alignment.expected")
    );
    Ok(())
}

#[test]
fn unordered_set_ctad() -> Result<(), String> {
    let out = common::run(include_str!("unordered_set/unordered_set_ctad.cpp"))?;
    assert_eq!(out, include_str!("unordered_set/unordered_set_ctad.expected"));
    Ok(())
}

#[test]
fn unordered_multiset_rehash_exception_safety() -> Result<(), String> {
    let out = common::run(
        r#"#include <cstdio>
#include <functional>
#include <unordered_set>

static int g_calls = 0;
static int g_throw_at = -1;

struct ThrowingEq {
    bool operator()(int a, int b) const {
        ++g_calls;
        if (g_calls == g_throw_at)
            throw 7;
        return a == b;
    }
};

struct ConstantHash {
    std::size_t operator()(int) const { return 1; }
};

int main() {
    std::unordered_multiset<int, ConstantHash, ThrowingEq> ms;
    ms.insert(1);
    ms.insert(1);
    ms.insert(2);
    ms.insert(2);
    std::size_t bc_before = ms.bucket_count();
    std::size_t sz_before = ms.size();
    g_calls = 0;
    g_throw_at = 1;
    int caught = 0;
    try {
        ms.rehash(64);
    } catch (int e) {
        caught = e;
    }
    g_throw_at = -1;
    std::printf("caught=%d unchanged=%d counts=%d %d\n",
                caught,
                (int)(ms.bucket_count() == bc_before && ms.size() == sz_before),
                (int)ms.count(1), (int)ms.count(2));
    return 0;
}
"#,
    )?;
    assert_eq!(out, "caught=7 unchanged=1 counts=2 2\n");
    Ok(())
}

#[test]
fn unordered_set_copy_exception_safety() -> Result<(), String> {
    let out = common::run(
        r#"#include <cstdio>
#include <functional>
#include <unordered_set>

static int g_live = 0;
static int g_copies = 0;
static int g_throw_at = -1;

struct BombKey {
    int v;
    explicit BombKey(int x) : v(x) { ++g_live; }
    BombKey(const BombKey& o) : v(o.v) {
        ++g_copies;
        if (g_copies == g_throw_at)
            throw 13;
        ++g_live;
    }
    BombKey(BombKey&& o) noexcept : v(o.v) { ++g_live; }
    ~BombKey() { --g_live; }
    bool operator==(const BombKey& o) const { return v == o.v; }
};

struct BombHash {
    std::size_t operator()(const BombKey& k) const { return static_cast<std::size_t>(k.v); }
};

int main() {
    int insert_caught = 0;
    int insert_unchanged = 0;
    int copy_caught = 0;
    {
        std::unordered_set<BombKey, BombHash> s;
        s.emplace(1);
        s.emplace(2);
        std::size_t sz = s.size();
        BombKey extra(3);
        g_copies = 0;
        g_throw_at = 1;
        try {
            s.insert(extra);
        } catch (int e) {
            insert_caught = e;
        }
        g_throw_at = -1;
        insert_unchanged = (int)(s.size() == sz && s.count(extra) == 0);

        s.emplace(4);
        g_copies = 0;
        g_throw_at = 2;
        try {
            std::unordered_set<BombKey, BombHash> bad_copy(s);
            (void)bad_copy;
        } catch (int e) {
            copy_caught = e;
        }
        g_throw_at = -1;
    }
    std::printf("insert_caught=%d unchanged=%d copy_caught=%d live=%d\n",
                insert_caught, insert_unchanged, copy_caught, g_live);
    return 0;
}
"#,
    )?;
    assert_eq!(out, "insert_caught=13 unchanged=1 copy_caught=13 live=0\n");
    Ok(())
}

#[test]
fn unordered_set_compile_fail_checks() -> Result<(), String> {
    common::assert_compile_error(
        r#"#include <unordered_set>
int main() {
    std::unordered_set<int> s = {1, 2};
    *s.begin() = 5;
}
"#,
        "const",
    )?;
    common::assert_compile_error(
        r#"#include <unordered_set>
int main() {
    std::unordered_set<int> s = {1, 2};
    *s.begin(0) = 5;
}
"#,
        "const",
    )?;
    common::assert_compile_error(
        r#"#include <functional>
#include <memory>
#include <unordered_set>
int main() {
    std::unordered_set<int, std::hash<int>, std::equal_to<int>, std::allocator<long> > bad;
}
"#,
        "Allocator::value_type must be same type as value_type",
    )?;
    common::assert_compile_error(
        r#"#include <functional>
#include <memory>
#include <unordered_set>
int main() {
    std::unordered_multiset<int, std::hash<int>, std::equal_to<int>, std::allocator<long> > bad;
}
"#,
        "Allocator::value_type must be same type as value_type",
    )?;
    common::assert_compile_error(
        r#"#include <unordered_map>
#include <unordered_set>
int main() {
    std::unordered_set<int> s;
    std::unordered_map<int, int> m;
    s.merge(m);
}
"#,
        "merge",
    )?;
    common::assert_compile_error(
        r#"#include <unordered_set>
#include <vector>
int main() {
    std::vector<int> v = {1, 2};
    std::unordered_set bad(v.begin(), v.end(), 0, 42);
}
"#,
        "unordered_set",
    )?;
    common::assert_compile_error(
        r#"#include <unordered_set>
int main() {
    std::unordered_set bad(1, 2);
}
"#,
        "unordered_set",
    )?;
    common::assert_compile_error(
        r#"#include <unordered_set>
int main() {
    std::unordered_set bad({1, 2}, 4, 99);
}
"#,
        "unordered_set",
    )?;
    Ok(())
}
