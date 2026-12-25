//! `<unordered_set>` runtime, exception-safety, and compile-fail tests.

use crate::common;

macro_rules! unordered_fixture {
    ($name:ident) => {
        #[test]
        fn $name() -> Result<(), String> {
            let out = common::run(include_str!(concat!(
                "unordered_set/",
                stringify!($name),
                ".cpp"
            )))?;
            assert_eq!(
                out,
                include_str!(concat!("unordered_set/", stringify!($name), ".expected"))
            );
            Ok(())
        }
    };
}

unordered_fixture!(unordered_set_basic);
unordered_fixture!(unordered_set_keys);
unordered_fixture!(unordered_multiset_basic);
unordered_fixture!(unordered_set_node_handle);
unordered_fixture!(unordered_set_allocators);
unordered_fixture!(unordered_set_fancy_pmr);
unordered_fixture!(unordered_set_alignment);
unordered_fixture!(unordered_set_ctad);

#[test]
fn unordered_set_incomplete_self_referential() -> Result<(), String> {
    let out = common::run(
        r#"#include <cstdio>
#include <unordered_set>

struct SelfNode;
struct SelfHash { std::size_t operator()(const SelfNode&) const; };
struct SelfEq { bool operator()(const SelfNode&, const SelfNode&) const; };
struct SelfNode {
    int id;
    std::unordered_set<SelfNode, SelfHash, SelfEq> children;
    SelfNode(int x = 0) : id(x) {}
};
std::size_t SelfHash::operator()(const SelfNode& n) const { return static_cast<std::size_t>(n.id); }
bool SelfEq::operator()(const SelfNode& a, const SelfNode& b) const { return a.id == b.id; }

struct SelfNodeDtor;
struct SelfHashD { std::size_t operator()(const SelfNodeDtor&) const; };
struct SelfEqD { bool operator()(const SelfNodeDtor&, const SelfNodeDtor&) const; };
struct SelfNodeDtor {
    int id;
    std::unordered_set<SelfNodeDtor, SelfHashD, SelfEqD> children;
    SelfNodeDtor(int x = 0) : id(x) {}
    ~SelfNodeDtor() {}
};
std::size_t SelfHashD::operator()(const SelfNodeDtor& n) const { return static_cast<std::size_t>(n.id); }
bool SelfEqD::operator()(const SelfNodeDtor& a, const SelfNodeDtor& b) const { return a.id == b.id; }

int main() {
    SelfNode root(1);
    SelfNode c(2);
    c.children.insert(SelfNode(3));
    root.children.insert(c);
    SelfNodeDtor droot(10);
    droot.children.insert(SelfNodeDtor(11));
    int node_ok = sizeof(std::__hash_node<SelfNode, void*>) >= 8 + sizeof(SelfNode);
    std::printf("%zu %zu %zu %d\n",
                root.children.size(),
                root.children.begin()->children.size(),
                droot.children.size(),
                node_ok);
    return 0;
}
"#,
    )?;
    assert_eq!(out, "1 1 1 1\n");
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
    for access in ["begin()", "begin(0)"] {
        let source = format!(
            r#"#include <unordered_set>
int main() {{
    std::unordered_set<int> s = {{1, 2}};
    *s.{access} = 5;
}}
"#
        );
        common::assert_compile_error(&source, "const")?;
    }
    for container in ["unordered_set", "unordered_multiset"] {
        let source = format!(
            r#"#include <unordered_set>
int main() {{
    std::{container}<int, std::hash<int>, std::equal_to<int>, std::allocator<long> > bad;
}}
"#
        );
        common::assert_compile_error(
            &source,
            "Allocator::value_type must be same type as value_type",
        )?;
    }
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
