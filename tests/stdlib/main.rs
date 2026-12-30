#[path = "../exceptions/common.rs"]
mod common;

mod climits;
mod cstdio;
mod cstring;
mod deque;
mod functional;
mod hash_table;
mod iterator;
mod memory;
mod memory_resource;
mod numeric;
mod queue;
mod regressions;
mod stack;
mod unordered_set;
mod vector;

#[test]
fn unused_iostream_does_not_pull_in_formatted_io() -> Result<(), cppbolt::CompileError> {
    let wasm = cppbolt::compile("#include <iostream>\nint main() {}")?;
    // Regression guard, not a size target: including <iostream> currently
    // emits 155,367 bytes because every registered class's virtual methods
    // and every global initializer are reachability roots. <ios> alone is
    // 110,763 bytes and <iosfwd> alone 24,796, so single-digit-KB modules
    // are unreachable without narrowing the virtual-method roots.
    assert!(
        wasm.len() < 170_000,
        "unused iostream grew the module to {} bytes",
        wasm.len()
    );
    Ok(())
}

#[test]
fn bits_stdcpp_includes_available_headers() -> Result<(), String> {
    let out = common::run(
        r#"#include <bits/stdc++.h>
#ifndef _LIBCPP_CSTRING
#error bits/stdc++.h did not include <cstring>
#endif
#ifndef _LIBCPP_EXECUTION
#error bits/stdc++.h did not include <execution>
#endif
#ifndef _LIBCPP_NUMERIC
#error bits/stdc++.h did not include <numeric>
#endif
#if !defined(__cpp_lib_gcd_lcm) || __cpp_lib_gcd_lcm != 201606L
#error __cpp_lib_gcd_lcm missing or wrong
#endif

int main() {
    std::vector<int> v = {3, 1, 2};
    std::sort(v.begin(), v.end());
    std::queue<int> q;
    q.push(4);
    std::priority_queue<int> pq;
    pq.push(5);
    std::stack<int> st;
    st.push(6);
    std::unordered_set<int> us;
    us.insert(7);
    std::cout << v[0] << " " << CHAR_BIT << " " << q.front() << " " << pq.top()
              << " " << st.top() << " " << *us.begin() << " " << std::strlen("cppbolt")
              << " " << std::gcd(12, 18) << "\n";
    return 0;
}"#,
    )?;
    assert_eq!(out, "1 8 4 5 6 7 7 6\n");
    Ok(())
}
