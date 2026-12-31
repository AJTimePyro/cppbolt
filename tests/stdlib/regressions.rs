//! Execution tests for compiler and standard-library regressions.

use crate::common;
use common::run;

#[test]
fn vector_push_back_string_literal() -> Result<(), String> {
    let out = run(r#"#include <iostream>
#include <string>
#include <vector>
int main() {
    std::vector<std::string> v;
    v.push_back("b");
    std::cout << "[" << v[0] << "]" << v[0].size();
    return 0;
}"#)?;
    assert_eq!(out, "[b]1");
    Ok(())
}

#[test]
fn vector_push_back_int_to_double() -> Result<(), String> {
    let out = run(r#"#include <iostream>
#include <vector>
int main() {
    std::vector<double> v;
    int x = 5;
    v.push_back(x);
    std::cout << v[0];
    return 0;
}"#)?;
    assert_eq!(out, "5");
    Ok(())
}

#[test]
fn vector_push_back_nested_init_list() -> Result<(), String> {
    let out = run(r#"#include <iostream>
#include <vector>
int main() {
    std::vector<std::vector<int>> res;
    res.push_back({1, 2});
    std::cout << res[0][0] << "," << res[0][1];
    return 0;
}"#)?;
    assert_eq!(out, "1,2");
    Ok(())
}

#[test]
fn ternary_cstring_and_string() -> Result<(), String> {
    let out = run(r#"#include <iostream>
#include <string>
std::string f(bool b) {
    std::string s = "abc";
    return b ? "0" : s;
}
int main() {
    std::string s = "abc";
    std::cout << f(false) << "|" << f(true) << "|";
    std::cout << (false ? "0" : s) << "|";
    std::cout << (true ? "0" : s) << "|";
    std::string r = false ? "0" : s;
    std::cout << r << "|";
    r = true ? "0" : s;
    std::cout << r;
    return 0;
}"#)?;
    assert_eq!(out, "abc|0|abc|0|abc|0");
    Ok(())
}

#[test]
fn vector_nested_fill_ctor() -> Result<(), String> {
    let out = run(r#"#include <iostream>
#include <vector>
int main() {
    std::vector<std::vector<int>> dp(3, std::vector<int>(4, -1));
    std::vector<std::vector<double>> dp2(2, std::vector<double>(2, 1.5));
    std::cout << dp[2][3] << "," << dp2[1][1];
    return 0;
}"#)?;
    assert_eq!(out, "-1,1.5");
    Ok(())
}

#[test]
fn vector_pointer_to_struct() -> Result<(), String> {
    let out = run(r#"#include <iostream>
#include <vector>
struct Node { int x; };
int main() {
    std::vector<Node*> v;
    v.push_back(new Node{42});
    std::cout << v[0]->x;
    return 0;
}"#)?;
    assert_eq!(out, "42");
    Ok(())
}

#[test]
fn string_to_string() -> Result<(), String> {
    let out = run(r#"#include <iostream>
#include <string>
int main() {
    std::cout << std::to_string(42) << "|";
    std::cout << std::to_string(-7) << "|";
    std::cout << std::to_string(0LL) << "|";
    std::cout << std::to_string(4294967295ULL) << "|";
    std::cout << std::to_string(3.5);
    return 0;
}"#)?;
    assert_eq!(out, "42|-7|0|4294967295|3.500000");
    Ok(())
}

#[test]
fn string_fill_rbegin_erase() -> Result<(), String> {
    let out = run(r#"#include <iostream>
#include <string>
int main() {
    std::string pad(3, ' ');
    std::string a = "hello";
    char last = *a.rbegin();
    std::string b = "abcdef";
    b.erase(b.begin(), b.begin() + 2);
    b.erase(b.begin());
    std::cout << pad.size() << last << b;
    return 0;
}"#)?;
    assert_eq!(out, "3odef");
    Ok(())
}

#[test]
fn string_plus_char() -> Result<(), String> {
    let out = run(r#"#include <iostream>
#include <string>
int main() {
    std::string p = "aab";
    std::string a = p + '$';
    std::string b = '^' + a;
    std::cout << b;
    return 0;
}"#)?;
    assert_eq!(out, "^aab$");
    Ok(())
}

#[test]
fn struct_binary_op_rejected() {
    let res = cppbolt::compile("struct S {}; int main() { S s; return s + 1; }");
    assert!(res.is_err(), "struct + int should not compile");
}

#[test]
fn set_init_list_and_range_for() -> Result<(), String> {
    let out = run(r#"#include <iostream>
#include <set>
int main() {
    std::set<int> st = {3, 1, 2, 2};
    for (auto x : st) std::cout << x;
    return 0;
}"#)?;
    assert_eq!(out, "123");
    Ok(())
}

#[test]
fn cctype_and_rand() -> Result<(), String> {
    let out = run(r#"#include <cctype>
#include <cstdlib>
#include <iostream>
int main() {
    std::cout << (std::isalnum('a') != 0) << (std::isalpha('a') != 0)
              << (std::isdigit('7') != 0) << (std::isspace(' ') != 0)
              << (std::islower('a') != 0) << (std::isupper('A') != 0)
              << (char)std::tolower('B') << (char)std::toupper('b');
    std::srand(123);
    int a = std::rand();
    std::srand(123);
    int b = std::rand();
    std::cout << "|" << (a == b) << "|" << (a >= 0 && a <= RAND_MAX);
    return 0;
}"#)?;
    assert_eq!(out, "111111bB|1|1");
    Ok(())
}

#[test]
fn parser_local_shadows_std_template() -> Result<(), String> {
    let out = run(r#"#include <cmath>
#include <iostream>
using namespace std;
double p(double x, double y) { return std::pow<double>(x, y); }
int main() {
    int pow = 2, y = 5;
    while (pow < y) { pow *= pow; }
    std::cout << pow << "|" << p(2.0, 3.0);
    return 0;
}"#)?;
    assert_eq!(out, "16|8");
    Ok(())
}

#[test]
fn lexer_alternative_operator_tokens() -> Result<(), String> {
    let out = run(r#"#include <iostream>
int main() {
    int c = 6; c and_eq 3;
    int d = 6; d or_eq 3;
    int e = 6; e xor_eq 3;
    std::cout << (6 and 3) << (0 or 2) << (not 0) << (1 not_eq 2)
              << (6 bitand 3) << (6 bitor 3) << (6 xor 3) << (compl 3)
              << c << d << e;
    return 0;
}"#)?;
    assert_eq!(out, "1111275-4275");
    Ok(())
}

#[test]
fn parser_decl_specifier_order() -> Result<(), String> {
    let out = run(r#"#include <iostream>
#include <string>
bool static cmp(const std::string& a, const std::string& b) { return a < b; }
int static x = 1;
class C {
public:
    bool static m() { return true; }
};
int main() {
    int static y = 2;
    std::cout << (cmp("a", "b") ? 1 : 0) << x << y << (C::m() ? 1 : 0);
    return 0;
}"#)?;
    assert_eq!(out, "1121");
    Ok(())
}

#[test]
fn algorithm_fill_member_array_begin_end() -> Result<(), String> {
    let out = run(r#"#include <algorithm>
#include <iostream>
#include <iterator>
#include <vector>
struct N { N* children[26]; };
int main() {
    N n{};
    std::fill(std::begin(n.children), std::end(n.children), nullptr);
    int ok = n.children[0] == nullptr && n.children[25] == nullptr;
    std::vector<int> v = {1, 2, 3};
    std::fill(std::begin(v), std::end(v), 7);
    std::cout << ok << "|" << v[0] << v[1] << v[2];
    return 0;
}"#)?;
    assert_eq!(out, "1|777");
    Ok(())
}

#[test]
fn to_string_non_finite_and_large_double() -> Result<(), String> {
    let out = run(r#"#include <iostream>
#include <string>
int main() {
    double inf = 1.0 / 0.0;
    std::cout << std::to_string(inf) << "|" << std::to_string(-inf) << "|"
              << std::to_string(inf - inf) << "|" << std::to_string(1.0e20);
    return 0;
}"#)?;
    assert_eq!(out, "inf|-inf|nan|100000000000000000000.000000");
    Ok(())
}

#[test]
fn template_array_deduction_preserves_const() -> Result<(), String> {
    let out = run(r#"#include <cstddef>
#include <iostream>
template <class T> struct IsConst { static const int value = 0; };
template <class T> struct IsConst<const T> { static const int value = 1; };
template <class T, size_t N>
size_t arr_len(T (&)[N]) { return N * 10 + IsConst<T>::value; }
int main() {
    const int a[3] = {1, 2, 3};
    int b[2] = {4, 5};
    std::cout << arr_len(a) << arr_len(b);
    return 0;
}"#)?;
    assert_eq!(out, "3120");
    Ok(())
}

#[test]
fn vector_pointer_to_const_prefixed_struct() -> Result<(), String> {
    let out = run(r#"#include <iostream>
#include <vector>
struct const_node { int x; };
int main() {
    std::vector<const_node*> v;
    v.push_back(new const_node{7});
    std::cout << v[0]->x;
    return 0;
}"#)?;
    assert_eq!(out, "7");
    Ok(())
}

#[test]
fn vector_range_ctor_nontype_dispatch() -> Result<(), String> {
    let out = run(r#"#include <iostream>
#include <vector>
int main() {
    int a[3] = {1, 2, 3};
    std::vector<int> v(a, a + 3);
    std::cout << v[0] << v[2];
    return 0;
}"#)?;
    assert_eq!(out, "13");
    Ok(())
}

#[test]
fn rand_low_bits_vary() -> Result<(), String> {
    let out = run(r#"#include <iostream>
#include <cstdlib>
int main() {
    std::srand(1);
    int seen = 0;
    for (int i = 0; i < 8; ++i) seen |= 1 << (std::rand() % 2);
    std::cout << seen;
    return 0;
}"#)?;
    assert_eq!(out, "3");
    Ok(())
}

#[test]
fn unqualified_vector_ptr_with_using_namespace_std() -> Result<(), String> {
    let out = run(r#"#include <iostream>
#include <vector>
using namespace std;
struct Node { int x; };
int main() {
    vector<Node*> v;
    v.push_back(new Node{7});
    cout << v[0]->x;
    return 0;
}"#)?;
    assert_eq!(out, "7");
    Ok(())
}

#[test]
fn for_init_assign_shadowing_std_count() -> Result<(), String> {
    let out = run(r#"#include <algorithm>
#include <iostream>
using namespace std;
int main() {
    int count;
    for (count = 0; count <= 3; count++) {}
    cout << count;
    return 0;
}"#)?;
    assert_eq!(out, "4");
    Ok(())
}

#[test]
fn for_init_decl_and_range_for_still_work() -> Result<(), String> {
    let out = run(r#"#include <iostream>
#include <vector>
using namespace std;
int main() {
    int sum = 0;
    for (int i = 1; i <= 3; ++i) sum += i;
    vector<int> v = {4, 5};
    for (auto x : v) sum += x;
    cout << sum;
    return 0;
}"#)?;
    assert_eq!(out, "15");
    Ok(())
}

#[test]
fn map_range_for_and_reverse_iterators() -> Result<(), String> {
    let out = run(r#"#include <iostream>
#include <map>
int main() {
    std::map<int, int> m;
    m[1] = 10;
    m[2] = 20;
    for (auto it : m) std::cout << it.first << ":" << it.second << " ";
    for (auto rit = m.rbegin(); rit != m.rend(); ++rit) {
        std::cout << rit->first << ":" << rit->second << " ";
    }
    std::map<int, int> empty;
    std::cout << (empty.rbegin() == empty.rend());
    return 0;
}"#)?;
    assert_eq!(out, "1:10 2:20 2:20 1:10 1");
    Ok(())
}

#[test]
fn nested_member_typedef_of_instantiated_template() -> Result<(), String> {
    let out = run(r#"#include <iostream>
template<typename T> struct Outer {
    struct Inner { typedef T value_type; };
};
typedef Outer<int>::Inner A;
typedef A::value_type V;
int main() {
    V x = 42;
    std::cout << x;
    return 0;
}"#)?;
    assert_eq!(out, "42");
    Ok(())
}

#[test]
fn string_pop_back_resize_back_and_relational() -> Result<(), String> {
    let out = run(r#"#include <iostream>
#include <string>
int main() {
    std::string s = "abc";
    s.pop_back();
    std::cout << s << ":" << s.back() << ":";
    s.resize(4, 'x');
    std::cout << s << ":";
    s.resize(2);
    std::cout << s << ":" << (s > "aa") << (s > "zz") << (s >= "ab") << (s <= "ab");
    return 0;
}"#)?;
    assert_eq!(out, "ab:b:abxx:ab:1011");
    Ok(())
}

#[test]
fn string_stoi_parses_int_and_pos() -> Result<(), String> {
    let out = run(r#"#include <iostream>
#include <string>
int main() {
    size_t idx = 0;
    std::cout << std::stoi("42") << " " << std::stoi("  -17abc", &idx) << " " << idx << " " << std::stoi("0xff", nullptr, 0);
    return 0;
}"#)?;
    assert_eq!(out, "42 -17 5 255");
    Ok(())
}

#[test]
fn new_value_init_zeroes_dirty_heap_and_trie_max_xor() -> Result<(), String> {
    let out = run(r#"#include <bits/stdc++.h>
using namespace std;
class node { public: node *left; node *right; };
class trie {
    node *root;
public:
    trie() { root = new node(); }
    void insert(int n) {
        node *temp = root;
        for (int i = 31; i >= 0; i--) {
            int bit = (n >> i) & 1;
            if (bit == 0) {
                if (temp->left == NULL) temp->left = new node();
                temp = temp->left;
            } else {
                if (temp->right == NULL) temp->right = new node();
                temp = temp->right;
            }
        }
    }
    int xorHelper(int value) {
        int curr = 0;
        node *temp = root;
        for (int j = 31; j >= 0; j--) {
            int bit = (value >> j) & 1;
            if (bit == 0) {
                if (temp->right != NULL) { temp = temp->right; curr += (1 << j); }
                else temp = temp->left;
            } else {
                if (temp->left != NULL) { temp = temp->left; curr += (1 << j); }
                else temp = temp->right;
            }
        }
        return curr;
    }
};
int main() {
    int *dirty = new int[16];
    for (int i = 0; i < 16; i++) dirty[i] = 0x12345678;
    delete[] dirty;
    node *check = new node();
    cout << (check->left == nullptr) << (check->right == nullptr) << ":";
    vector<int> arr = {0, 1, 2, 3, 4};
    vector<vector<int>> queries = {{3, 1}, {1, 3}, {5, 6}};
    vector<int> ans(3);
    vector<vector<int>> qry;
    for (int i = 0; i < 3; i++) qry.push_back({queries[i][1], queries[i][0], i});
    sort(qry.begin(), qry.end());
    int j = 0;
    trie tree;
    for (int i = 0; i < 3; i++) {
        while (j < arr.size() && arr[j] <= qry[i][0]) tree.insert(arr[j++]);
        ans[qry[i][2]] = tree.xorHelper(qry[i][1]);
    }
    for (auto it : ans) cout << it << ' ';
    return 0;
}"#)?;
    assert_eq!(out, "11:3 3 7 ");
    Ok(())
}

#[test]
fn browser_history_byval_string_ctor_no_double_free() -> Result<(), String> {
    let out = run(r#"#include <bits/stdc++.h>
using namespace std;
class Node {
public:
    string data;
    Node* prev;
    Node* next;
    Node(string x) { data = x; prev = nullptr; next = nullptr; }
};
class BrowserHistory {
public:
    Node* curr;
    BrowserHistory(string homepage) { curr = new Node(homepage); }
    void visit(string url) {
        Node* urlNode = new Node(url);
        urlNode->prev = curr;
        curr->next = urlNode;
        curr = urlNode;
    }
    string back(int step) {
        Node* trav = curr;
        while (trav->prev != nullptr && step > 0) { trav = trav->prev; step--; }
        curr = trav;
        return curr->data;
    }
    string forward(int step) {
        Node* trav = curr;
        while (trav->next != nullptr && step > 0) { trav = trav->next; step--; }
        curr = trav;
        return curr->data;
    }
};
int main() {
    BrowserHistory obj("gfg.org");
    obj.visit("google.com");
    obj.visit("facebook.com");
    obj.visit("youtube.com");
    cout << obj.back(1) << "\n" << obj.back(1) << "\n" << obj.forward(1) << "\n";
    obj.visit("linkedin.com");
    cout << obj.forward(2) << "\n" << obj.back(2) << "\n" << obj.back(7) << "\n";
    Node* direct = new Node("direct.org");
    cout << direct->data << "\n";
    return 0;
}"#)?;
    assert_eq!(
        out,
        "facebook.com\ngoogle.com\nfacebook.com\nlinkedin.com\ngoogle.com\ngfg.org\ndirect.org\n"
    );
    Ok(())
}

#[test]
fn segment_tree_min_max_pair_lvalue_ternary() -> Result<(), String> {
    let out = run(r#"#include <bits/stdc++.h>
using namespace std;

vector<pair<int, int>> seg;
int n;

void build(int idx, int low, int high, vector<int> &arr) {
    if (low == high) { seg[idx] = {arr[low], arr[low]}; return; }
    int mid = (low + high) / 2;
    build(2 * idx + 1, low, mid, arr);
    build(2 * idx + 2, mid + 1, high, arr);
    seg[idx].first = min(seg[2 * idx + 1].first, seg[2 * idx + 2].first);
    seg[idx].second = max(seg[2 * idx + 1].second, seg[2 * idx + 2].second);
}

pair<int, int> query(int idx, int low, int high, int l, int r) {
    if (r < low || high < l) return {INT_MAX, INT_MIN};
    if (l <= low && high <= r) return seg[idx];
    int mid = (low + high) / 2;
    auto left = query(2 * idx + 1, low, mid, l, r);
    auto right = query(2 * idx + 2, mid + 1, high, l, r);
    return {min(left.first, right.first), max(left.second, right.second)};
}

void update(int idx, int low, int high, int pos, int val) {
    if (low == high) { seg[idx] = {val, val}; return; }
    int mid = (low + high) / 2;
    if (pos <= mid) update(2 * idx + 1, low, mid, pos, val);
    else update(2 * idx + 2, mid + 1, high, pos, val);
    seg[idx].first = min(seg[2 * idx + 1].first, seg[2 * idx + 2].first);
    seg[idx].second = max(seg[2 * idx + 1].second, seg[2 * idx + 2].second);
}

int main() {
    vector<int> arr = {11, 3, 7, 5, 9, 1};
    n = arr.size();
    seg.assign(4 * n, {INT_MAX, INT_MIN});
    build(0, 0, n - 1, arr);
    auto q1 = query(0, 0, n - 1, 0, 2);
    update(0, 0, n - 1, 3, 17);
    auto q2 = query(0, 0, n - 1, 0, 5);
    cout << "[[" << q1.first << ", " << q1.second << "], [" << q2.first << ", " << q2.second << "]]";
    return 0;
}"#)?;
    assert_eq!(out, "[[3, 11], [1, 17]]");
    Ok(())
}

#[test]
fn ternary_mixed_type_branches_materialize_prvalue() -> Result<(), String> {
    let out = run(r#"#include <iostream>
int main() {
    int i = 7;
    double d = 2.5;
    bool c = true;
    const double& r = c ? i : d;
    std::cout << r;
    return 0;
}"#)?;
    assert_eq!(out, "7");
    Ok(())
}

#[test]
fn new_array_value_init_zeroes_dirty_heap() -> Result<(), String> {
    let out = run(r#"#include <iostream>
struct Node { int* left; int* right; };
int main() {
    Node* dirty = new Node[4];
    for (int i = 0; i < 4; i++) { dirty[i].left = (int*)0x12345678; dirty[i].right = (int*)0x12345678; }
    delete[] dirty;
    Node* arr = new Node[4]();
    std::cout << (arr[0].left == nullptr) << (arr[3].right == nullptr) << ":";
    int* dirty2 = new int[8];
    for (int i = 0; i < 8; i++) dirty2[i] = 0x12345678;
    delete[] dirty2;
    int* nums = new int[8]();
    std::cout << nums[0] << nums[7];
    return 0;
}"#)?;
    assert_eq!(out, "11:00");
    Ok(())
}

#[test]
fn map_and_set_copy_move_deep_copy() -> Result<(), String> {
    let out = run(r#"#include <iostream>
#include <map>
#include <set>
int main() {
    std::map<int, int> m1;
    m1[1] = 10;
    m1[2] = 20;
    {
        std::map<int, int> m2 = m1;
        m2[1] = 99;
        std::map<int, int> m3;
        m3 = m2;
        m3[3] = 30;
        std::cout << m2[1] << ":" << m3.size() << ":";
    }
    {
        std::map<int, int> m4 = static_cast<std::map<int, int>&&>(m1);
        m4[1] = 88;
        std::cout << m4[1] << ":" << m4[2] << ":";
    }
    std::cout << m1[1] << ":" << m1[2] << ":";
    std::set<int> s1 = {1, 2};
    {
        std::set<int> s2 = s1;
        s2.insert(3);
        std::cout << s2.size() << ":";
    }
    std::cout << s1.size();
    return 0;
}"#)?;
    // The moved-from map is valid but unspecified; the adapted map leaves it
    // empty like libc++ does, so the last two reads insert default values.
    assert_eq!(out, "99:3:88:20:0:0:3:2");
    Ok(())
}

#[test]
fn string_stoi_incomplete_hex_prefix() -> Result<(), String> {
    let out = run(r#"#include <iostream>
#include <string>
int main() {
    size_t idx1 = 99, idx2 = 99;
    int a = std::stoi("0x", &idx1, 0);
    int b = std::stoi("0x", &idx2, 16);
    std::cout << a << ":" << idx1 << " " << b << ":" << idx2;
    return 0;
}"#)?;
    assert_eq!(out, "0:1 0:1");
    Ok(())
}

#[test]
fn set_reverse_iterators() -> Result<(), String> {
    let out = run(r#"#include <iostream>
#include <set>
int main() {
    std::set<int> s = {1, 2, 3};
    for (auto rit = s.rbegin(); rit != s.rend(); ++rit) std::cout << *rit;
    std::set<int> empty;
    std::cout << ":" << (empty.rbegin() == empty.rend());
    return 0;
}"#)?;
    assert_eq!(out, "321:1");
    Ok(())
}

#[test]
fn alignas_type_deferred_until_layout() -> Result<(), String> {
    let out = run(r#"#include <cstddef>
#include <cstdio>
#include <detail/containers/hash_table.h>
#include <memory>
#include <utility>

struct alignas(32) BigAlign {
    int v;
    explicit BigAlign(int x) : v(x) {}
    bool operator==(const BigAlign& other) const { return v == other.v; }
};

struct BigHash {
    std::size_t operator()(const BigAlign& x) const { return static_cast<std::size_t>(x.v); }
};

struct BigEq {
    bool operator()(const BigAlign& a, const BigAlign& b) const { return a.v == b.v; }
};

struct ConcreteNode {
    void* next;
    std::size_t h;
    alignas(BigAlign) char buf[sizeof(BigAlign)];
};

template <class T>
struct AliasNode {
    using V = T;
    void* next;
    std::size_t h;
    alignas(V) char buf[sizeof(V)];
};

int main() {
    using BigTable =
        std::__hash_table_impl<BigAlign, BigHash, BigEq, std::allocator<BigAlign>>;
    BigTable t;
    auto res = t.__emplace_unique(BigAlign(42));
    std::size_t addr = reinterpret_cast<std::size_t>(&(*res.first));

    std::printf(
        "%zu:%zu %zu:%zu %zu:%zu %zu:%zu:%zu:%zu %zu:%d\n",
        sizeof(ConcreteNode),
        alignof(ConcreteNode),
        sizeof(AliasNode<BigAlign>),
        alignof(AliasNode<BigAlign>),
        alignof(AliasNode<double>),
        alignof(AliasNode<long long>),
        alignof(std::__hash_node<BigAlign, void*>),
        alignof(std::__hash_node<double, void*>),
        alignof(std::__hash_node<long long, void*>),
        alignof(std::__hash_node<std::pair<const int, double>, void*>),
        addr % 32,
        res.first->v
    );
    return 0;
}"#)?;
    assert_eq!(out, "64:32 64:32 8:8 32:8:8:8 0:42\n");

    let err = cppbolt::compile(
        r#"struct alignas(32) BigAlign { int v; };
void take(char (&)[4]) {}
int main() {
    alignas(BigAlign) const char c[4] = "xyz";
    take(c);
    return 0;
}"#,
    );
    assert!(
        err.is_err(),
        "alignas(BigAlign) const char[4] must not bind to char (&)[4]"
    );
    Ok(())
}

#[test]
fn type_identity_member_typedefs_in_member_template_constraints() -> Result<(), String> {
    let out = run(r#"#include <cstdio>
#include <type_traits>
namespace t {
template <class V, class H = int, class A = int>
struct S {
    using key_type = std::type_identity_t<V>;
    typedef std::type_identity_t<A> allocator_type;
    template <class Src, class = std::enable_if_t<std::is_same<typename Src::key_type, key_type>::value>>
    int f(Src&) { return 1; }
    template <class Src, class = std::enable_if_t<std::is_same<typename Src::allocator_type, allocator_type>::value>>
    int g(Src&) { return 2; }
};
}
int main() {
    t::S<int> a;
    t::S<int, long, int> b;
    std::printf("%d %d\n", a.f(b), a.g(b));
    return 0;
}"#)?;
    assert_eq!(out, "1 2\n");

    common::assert_compile_error(
        r#"#include <type_traits>
namespace t {
template <class V, class H = int>
struct S {
    using key_type = std::type_identity_t<V>;
    template <class Src, class = std::enable_if_t<std::is_same<typename Src::key_type, key_type>::value>>
    void f(Src&) {}
};
}
int main() {
    t::S<int> a;
    t::S<double> b;
    a.f(b);
    return 0;
}"#,
        "no matching member function",
    )
}

#[test]
fn qualified_ctad_in_user_namespaces() -> Result<(), String> {
    let out = run(r#"#include <cstdio>
namespace ns {
template <class T> struct Box { T v; Box(T x) : v(x) {} };
template <class T> Box(T) -> Box<T>;
template <class T> struct Implicit { T v; Implicit(T x) : v(x) {} };
}
namespace a { namespace b {
template <class T> struct Box { T v; Box(T x) : v(x) {} };
template <class T> Box(T) -> Box<T>;
} }
int main() {
    ns::Box b1(42);
    ns::Box b2{43};
    auto b3 = ns::Box(44);
    ns::Implicit im(45);
    a::b::Box c(7);
    std::printf("%d %d %d %d %d\n", b1.v, b2.v, b3.v, im.v, c.v);
    return 0;
}"#)?;
    assert_eq!(out, "42 43 44 45 7\n");

    common::assert_compile_error(
        r#"namespace ns {
struct Plain { int v; };
}
int main() {
    ns::not_a_template(42);
    return 0;
}"#,
        "Undefined function 'ns::not_a_template'",
    )
}

#[test]
fn member_template_deduction_with_nested_allocator_arg() -> Result<(), String> {
    let out = run(r#"#include <cstdio>
#include <functional>
#include <memory>
struct AltHash {
    std::size_t operator()(int x) const { return static_cast<std::size_t>(x); }
};
struct AltEq {
    bool operator()(int a, int b) const { return a == b; }
};
template <class V, class H = std::hash<V>, class A = std::allocator<V>>
struct S {
    template <class H2>
    int g(S<V, H2, A>&) { return 1; }
};
template <class V, class H = std::hash<V>, class P = std::equal_to<V>, class A = std::allocator<V>>
struct M {
    using key_type = V;
    using allocator_type = A;
    template <class H2, class P2>
    int merge(M<key_type, H2, P2, allocator_type>&) { return 2; }
    template <class H2, class P2>
    int merge(M<key_type, H2, P2, allocator_type>&&) { return 3; }
};
int main() {
    S<int> s1;
    S<int, AltHash> s2;
    M<int> m1;
    M<int, AltHash, AltEq> m2;
    std::printf("%d %d %d\n", s1.g(s2), m1.merge(m2), m1.merge(M<int, AltHash, AltEq>()));
    return 0;
}"#)?;
    assert_eq!(out, "1 2 3\n");

    common::assert_compile_error(
        r#"#include <functional>
#include <memory>
struct AltHash {
    std::size_t operator()(int x) const { return static_cast<std::size_t>(x); }
};
template <class V, class H = std::hash<V>, class A = std::allocator<V>>
struct S {
    template <class H2>
    void g(S<V, H2, A>&) {}
};
int main() {
    S<int> s1;
    S<int, AltHash, std::allocator<long>> s2;
    s1.g(s2);
    return 0;
}"#,
        "no matching member function",
    )
}

#[test]
fn incomplete_object_types_are_rejected() -> Result<(), String> {
    common::assert_compile_error(
        r#"struct Incomplete;
struct Bad { Incomplete x; };
int main() { return 0; }"#,
        "incomplete type 'Incomplete'",
    )?;
    common::assert_compile_error(
        r#"struct Incomplete;
int x = sizeof(Incomplete);
int main() { return x; }"#,
        "incomplete type 'Incomplete'",
    )?;
    common::assert_compile_error(
        r#"#include <functional>
#include <memory>
#include <detail/containers/hash_table.h>
struct Incomplete;
struct Bad {
    std::__hash_node<Incomplete, void*> n;
};
int main() { return 0; }"#,
        "incomplete type 'Incomplete'",
    )?;
    common::assert_compile_error(
        r#"struct Incomplete;
constexpr bool e = __is_empty(Incomplete);
int main() { return e; }"#,
        "incomplete type 'Incomplete'",
    )?;
    common::assert_compile_error(
        r#"template <class T> struct A : A<T> {};
int main() { A<int> a; (void)a; return 0; }"#,
        "invalid use of incomplete type 'A<int>' as base class",
    )
}

#[test]
fn alignas_handles_root_qualified_and_lazy_specializations() -> Result<(), String> {
    let out = run(r#"#include <cstdio>
struct alignas(32) BigAlign { char c; };
template <class T> struct LazyAlign { alignas(32) T v; };
struct alignas(::BigAlign) H1 { char c; };
struct H2 { LazyAlign<int>* p; };
struct alignas(LazyAlign<int>) H3 { char c; };
int main() {
    std::printf("%zu %zu\n", alignof(H1), alignof(H3));
    return 0;
}"#)?;
    assert_eq!(out, "32 32\n");
    Ok(())
}

#[test]
fn ref_param_completion_propagates_hard_errors() -> Result<(), String> {
    common::assert_compile_error(
        r#"template <class T> struct Bad {
    static_assert(sizeof(T) == 999, "bad size");
    T v;
};
void take(const Bad<int>&) {}
int main() {
    const Bad<int>* p = nullptr;
    take(*p);
    return 0;
}"#,
        "bad size",
    )
}

#[test]
fn root_qualified_global_alias_in_template_arg_resolves() -> Result<(), String> {
    let out = run(r#"#include <cstdio>
struct Target { int v; };
using GlobalAlias = Target;
namespace ns {
struct Target { int v; };
using GlobalAlias = Target;
template <class T> struct Wrap { using type = T; };
int run_test() {
    Wrap<::GlobalAlias>::type x{42};
    return x.v;
}
}
int main() {
    std::printf("%d\n", ns::run_test());
    return 0;
}"#)?;
    assert_eq!(out, "42\n");
    Ok(())
}

#[test]
fn member_template_deduction_nested_function_and_wrappers() -> Result<(), String> {
    let out = run(r#"#include <cstdio>
#include <memory>
template <class T> struct Wrap {};
template <class V, class H = int, class A = Wrap<void(*)(std::allocator<V>)>>
struct S1 {
    template <class H2>
    int f(S1<V, H2, A>&) { return 1; }
};
template <class V, class H = int, class A = Wrap<int(*)(const std::allocator<V>&, std::allocator<V>*)>>
struct S2 {
    template <class H2>
    int g(S2<V, H2, A>&) { return 2; }
};
template <class V, class H = int, class A = Wrap<std::allocator<V>[2]>>
struct S3 {
    template <class H2>
    int h(S3<V, H2, A>&) { return 3; }
};
int main() {
    S1<int> a1;
    S1<int, long, Wrap<void(*)(allocator<int>)>> b1;
    S2<int> a2;
    S2<int, long, Wrap<int(*)(const allocator<int>&, allocator<int>*)>> b2;
    S3<int> a3;
    S3<int, long, Wrap<allocator<int>[2]>> b3;
    std::printf("%d %d %d\n", a1.f(b1), a2.g(b2), a3.h(b3));
    return 0;
}"#)?;
    assert_eq!(out, "1 2 3\n");

    common::assert_compile_error(
        r#"#include <memory>
template <class T> struct Wrap {};
template <class V, class H = int, class A = Wrap<void(*)(std::allocator<V>)>>
struct S {
    template <class H2>
    int f(S<V, H2, A>&) { return 1; }
};
int main() {
    S<int> a;
    S<int, long, Wrap<void(*)(allocator<long>)>> b;
    return a.f(b);
}"#,
        "no matching member function",
    )?;
    common::assert_compile_error(
        r#"#include <memory>
template <class T> struct Wrap {};
template <class V, class H = int, class A = Wrap<void(*)(std::allocator<V>)>>
struct S {
    template <class H2>
    int f(S<V, H2, A>&) { return 1; }
};
int main() {
    S<int> a;
    S<int, long, Wrap<int(*)(allocator<int>)>> b;
    return a.f(b);
}"#,
        "no matching member function",
    )?;
    common::assert_compile_error(
        r#"#include <memory>
template <class T> struct Wrap {};
template <class V, class H = int, class A = Wrap<void(*)(std::allocator<V>)>>
struct S {
    template <class H2>
    int f(S<V, H2, A>&) { return 1; }
};
int main() {
    S<int> a;
    S<int, long, Wrap<void(*)(const allocator<int>)>> b;
    return a.f(b);
}"#,
        "no matching member function",
    )?;
    common::assert_compile_error(
        r#"template <class T> struct Wrap {};
template <class V, class H = int, class A = Wrap<void(*)() noexcept>>
struct S {
    template <class H2>
    int f(S<V, H2, A>&) { return 1; }
};
int main() {
    S<int> a;
    S<int, long, Wrap<void(*)()>> b;
    return a.f(b);
}"#,
        "no matching member function",
    )
}

#[test]
fn root_qualified_names_avoid_injected_and_std_collisions() -> Result<(), String> {
    let out = run(r#"#include <cstdio>
#include <vector>
struct Box { int g; };
namespace ns {
template <class T> struct Box {
    T v;
    Box(T x) : v(x) {}
    Box(const ::Box& b) : v(b.g + 100) {}
};
}
int main() {
    ::Box g{5};
    ns::Box b1(42);
    ns::Box<int> b2(g);
    ::std::vector<int> vec;
    vec.push_back(7);
    std::printf("%d %d %d\n", b1.v, b2.v, vec[0]);
    return 0;
}"#)?;
    assert_eq!(out, "42 105 7\n");

    common::assert_compile_error(
        r#"struct pair_tag {};
namespace std { struct pair_tag {}; }
template <class T> struct Wrap {};
template <class V, class H = int, class A = Wrap<::pair_tag>>
struct S {
    template <class H2>
    int f(S<V, H2, A>&) { return 1; }
};
int main() {
    S<int> s1;
    S<int, long, Wrap<std::pair_tag>> s2;
    return s1.f(s2);
}"#,
        "no matching member function",
    )?;

    common::assert_compile_error(
        r#"template <class T> struct Box { T g; Box(T x) : g(x) {} };
namespace ns {
template <class T> struct Box { T v; Box(T x) : v(x) {} };
template <class T> Box(T) -> Box<T>;
template <class T> Box(T, T) -> ::Box<T>;
}
int main() {
    ns::Box b2(1, 2);
    return b2.v;
}"#,
        "Undefined function",
    )
}

#[test]
fn const_method_calling_static_member_returns_struct() -> Result<(), String> {
    let out = run(r#"#include <cstdio>
struct Pair { int a; int b; };
struct S {
    static Pair make(int x) { return Pair{x, x + 1}; }
    int get(int x) const { return make(x).b; }
};
int main() {
    const S s{};
    std::printf("%d\n", s.get(41));
    return 0;
}"#)?;
    assert_eq!(out, "42\n");
    Ok(())
}

#[test]
fn pending_method_completes_by_value_signature_types() -> Result<(), String> {
    common::assert_compile_error(
        r#"struct Incomplete;
template <class T> struct Box { char buf[sizeof(T)]; };
struct S {
    template <class T>
    Box<T> make() { return Box<T>{}; }
};
int main() {
    S s;
    auto x = s.make<Incomplete>();
    (void)x;
    return 0;
}"#,
        "incomplete type 'Incomplete'",
    )
}

#[test]
fn common_type_and_ternary_preserve_narrow_same_types() -> Result<(), String> {
    let out = run(r#"#include <type_traits>
static_assert(std::is_same_v<std::common_type_t<bool, bool>, bool>, "bool");
static_assert(std::is_same_v<std::common_type_t<char, char>, char>, "char");
static_assert(std::is_same_v<std::common_type_t<signed char, signed char>, signed char>, "signed char");
static_assert(std::is_same_v<std::common_type_t<unsigned char, unsigned char>, unsigned char>, "unsigned char");
static_assert(std::is_same_v<std::common_type_t<short, short>, short>, "short");
static_assert(std::is_same_v<std::common_type_t<unsigned short, unsigned short>, unsigned short>, "unsigned short");

static_assert(std::is_same_v<decltype(false ? (short)1 : (short)2), short>, "ternary short");
static_assert(std::is_same_v<decltype(false ? (const short)1 : (short)2), short>, "ternary const short");

static_assert(std::is_same_v<std::common_type_t<short, unsigned short>, int>, "short + unsigned short");
static_assert(std::is_same_v<std::common_type_t<signed char, unsigned char>, int>, "signed char + unsigned char");
static_assert(std::is_same_v<decltype(false ? (short)1 : (unsigned short)2), int>, "ternary short + unsigned short");

int main() { return 0; }
"#)?;
    assert_eq!(out, "");
    Ok(())
}

#[test]
fn constexpr_template_dispatch_does_not_truncate() -> Result<(), String> {
    let out = run(r#"template <class T, class U>
constexpr U add_as(T a, U b) { return static_cast<U>(a) + b; }
static_assert(add_as(1, 2u) == 3u);
static_assert(add_as(10000000000LL, 2ULL) == 10000000002ULL);

template <class T>
constexpr int ctz_probe(T x) {
    int n = 0;
    while ((x & 1) == 0) {
        x >>= 1;
        ++n;
    }
    return n;
}
template <class T>
constexpr int wrap_ctz(T x) { return ctz_probe(x); }
static_assert(wrap_ctz(8u) == 3);
static_assert(wrap_ctz(1ULL << 40) == 40);

int main() { return 0; }
"#)?;
    assert_eq!(out, "");
    Ok(())
}

#[test]
fn dependent_direct_init_resolves_scalar_and_class_value_type() -> Result<(), String> {
    let out = run(r#"#include <cstdio>
#include <iterator>

struct It {
    using value_type = int;
    using difference_type = long;
    using pointer = const int*;
    using reference = const int&;
    using iterator_category = std::input_iterator_tag;
    int val;
    int operator*() const { return val; }
};

struct Wrap {
    int v;
    explicit Wrap(int x) : v(x) {}
};

struct ObjIt {
    using value_type = Wrap;
    using difference_type = long;
    using pointer = const Wrap*;
    using reference = const Wrap&;
    using iterator_category = std::input_iterator_tag;
    int val;
    int operator*() const { return val; }
};

template <class I>
int direct_scalar(I first) {
    typename std::iterator_traits<I>::value_type t(*first);
    return t;
}

template <class I>
int typedef_scalar(I first) {
    typedef typename std::iterator_traits<I>::value_type Val;
    Val t(*first);
    return t;
}

template <class I>
int direct_wrap(I first) {
    typename std::iterator_traits<I>::value_type w(*first);
    return w.v;
}

int main() {
    It it{7};
    ObjIt oit{13};
    std::printf("%d,%d,%d\n", direct_scalar(it), typedef_scalar(it), direct_wrap(oit));
    return 0;
}
"#)?;
    assert_eq!(out, "7,7,13\n");

    let res = cppbolt::compile(
        r#"template <class T> struct Traits;
template <> struct Traits<int> { using value_type = int; };
template <class T>
int bad(T x) {
    (void)x;
    typename Traits<T>::value_type v(1, 2);
    return v;
}
int main() {
    return bad(0);
}
"#,
    );
    assert!(
        res.is_err(),
        "multi-arg direct init of scalar dependent value_type must fail"
    );
    Ok(())
}

#[test]
fn comma_guard_ignores_overloaded_operator_comma() -> Result<(), String> {
    let out = run(r#"#include <cstdio>

static int g_comma_calls = 0;

struct It {
    int* p;
    int& operator*() const { return *p; }
    It& operator++() { ++p; return *this; }
    bool operator!=(const It& o) const { return p != o.p; }
};

void operator,(const It&, const It&) { ++g_comma_calls; }

int main() {
    int src[3] = {10, 20, 30};
    int dst[3] = {0, 0, 0};
    It f{src};
    It l{src + 3};
    It out{dst};
    for (; f != l; ++f, (void)++out) {
        *out = *f;
    }
    int calls_after_loop = g_comma_calls;
    f, l;
    std::printf("%d,%d,%d,%d,%d\n", dst[0], dst[1], dst[2], calls_after_loop, g_comma_calls);
    return 0;
}
"#)?;
    assert_eq!(out, "10,20,30,0,1\n");
    Ok(())
}

#[test]
fn numeric_limits_cv_is_signed_ld_and_countr_zero() -> Result<(), String> {
    let out = run(r#"#include <climits>
#include <cstdio>
#include <detail/bit/countr.h>
#include <limits>
#include <type_traits>

static_assert(std::numeric_limits<const int>::is_specialized);
static_assert(std::numeric_limits<const int>::min() == INT_MIN);
static_assert(std::numeric_limits<volatile int>::min() == INT_MIN);
static_assert(std::numeric_limits<const volatile int>::min() == INT_MIN);
// Parser currently drops `volatile`, so these resolve to the plain `int` specialization.
static_assert(std::is_same_v<std::numeric_limits<volatile int>, std::numeric_limits<int>>);
static_assert(std::is_signed_v<long double>);
static_assert(std::__countr_zero(0u) == 32);
static_assert(std::__countr_zero(1u) == 0);
static_assert(std::__countr_zero(8u) == 3);
static_assert(std::__countr_zero(0ULL) == 64);
static_assert(std::__countr_zero(1ULL << 63) == 63);

int main() {
    unsigned int u0 = 0u;
    unsigned int u1 = 1u;
    unsigned int u8 = 8u;
    unsigned int u24 = 24u;
    unsigned long long ull0 = 0ULL;
    unsigned long long ull_hi = 1ULL << 63;
    unsigned long long ull_40 = 1ULL << 40;
    std::printf(
        "%d,%d,%d,%d,%d,%d,%d\n",
        std::__countr_zero(u0),
        std::__countr_zero(u1),
        std::__countr_zero(u8),
        std::__countr_zero(u24),
        std::__countr_zero(ull0),
        std::__countr_zero(ull_hi),
        std::__countr_zero(ull_40)
    );
    return 0;
}
"#)?;
    assert_eq!(out, "32,0,3,3,64,63,40\n");
    Ok(())
}

#[test]
fn mismatched_typed_init_list_is_rejected() -> Result<(), String> {
    common::assert_compile_error(
        r#"
struct A { int x; };
struct B { int y; };
int main() {
    A a{1};
    a = B{2};
    return a.x;
}
"#,
        "cannot assign",
    )?;
    common::assert_compile_error(
        r#"
struct A { int x; };
struct B { int y; };
int f(const A& a) { return a.x; }
int main() {
    return f(B{2});
}
"#,
        "cannot convert",
    )
}

#[test]
fn void_operator_assign_emits_no_drop() -> Result<(), String> {
    let out = common::run(
        r#"
#include <cstdio>
struct X { int v; };
struct Y {
    int v;
    void operator=(const X& x) { v = x.v; }
};
struct Z {
    int v;
    Z& operator=(const X& x) { v = x.v; return *this; }
};
int main() {
    X x{7};
    Y y{0};
    y = x;
    int sum = y.v;
    for (int i = 0; i < 2; ++i, y = x) {
        sum += y.v;
    }
    Z z1{0}, z2{0};
    z1 = z2 = x;
    std::printf("%d %d %d\n", sum, z1.v, z2.v);
    return 0;
}
"#,
    )?;
    assert_eq!(out, "21 7 7\n");

    common::assert_compile_error(
        r#"
struct X { int v; };
struct Y {
    int v;
    void operator=(const X& x) { v = x.v; }
};
int main() {
    X x{1};
    Y y1{0}, y2{0};
    y1 = y2 = x;
    return y1.v;
}
"#,
        "cannot assign",
    )
}

#[test]
fn const_pointer_and_arrow_preserve_pointee_constness() -> Result<(), String> {
    let out = common::run(
        r#"
#include <cstdio>
struct Inner {
    int v;
    int get() { return 1; }
    int get() const { return 2; }
};
struct NonConstPtr {
    Inner* p;
    Inner* operator->() const { return p; }
};
struct ConstPtr {
    const Inner* p;
    const Inner* operator->() const { return p; }
};
struct Holder {
    NonConstPtr nc;
    ConstPtr c;
    int check() const { return nc->get() * 10 + c->get(); }
};
int main() {
    Inner obj{42};
    Inner* const pc = &obj;
    const Inner* const cpc = &obj;
    Holder h{};
    h.nc.p = &obj;
    h.c.p = &obj;
    std::printf("%d %d %d\n", pc->get(), cpc->get(), h.check());
    return 0;
}
"#,
    )?;
    assert_eq!(out, "1 2 12\n");
    Ok(())
}

#[test]
fn braced_void_operator_assign_emits_no_drop() -> Result<(), String> {
    let out = common::run(
        r#"
#include <cstdio>
#include <initializer_list>
struct Y {
    int sum;
    void operator=(std::initializer_list<int> il) {
        sum = 0;
        for (int x : il) sum += x;
    }
};
struct W {
    int a, b;
    void operator=(const W& o) { a = o.a; b = o.b; }
};
int main() {
    Y y{0};
    y = {3, 4};
    W w{0, 0};
    w = {5, 6};
    std::printf("%d %d %d\n", y.sum, w.a, w.b);
    return 0;
}
"#,
    )?;
    assert_eq!(out, "7 5 6\n");
    common::assert_compile_error(
        r#"
#include <initializer_list>
struct Y {
    int sum;
    void operator=(std::initializer_list<int> il) { sum = (int)il.size(); }
};
int main() {
    Y y1{0}, y2{0};
    y1 = y2 = {1, 2};
    return y1.sum;
}
"#,
        "cannot assign",
    )
}

#[test]
fn scalar_braced_init_list_validates_arity_and_type() -> Result<(), String> {
    let out = common::run(
        r#"
#include <cstdio>
struct Pair { int a, b; };
int f(int) { return 1; }
int f(Pair) { return 2; }
int main() {
    std::printf("%d\n", f({1, 2}));
    return 0;
}
"#,
    )?;
    assert_eq!(out, "2\n");
    common::assert_compile_error(r#"int main() { return int({1, 2}); }"#, "cannot convert")?;
    common::assert_compile_error(r#"int main() { return int({"bad"}); }"#, "cannot convert")
}

#[test]
fn lazy_traits_and_sizeof_qualified_template_arg() -> Result<(), String> {
    let out = common::run(
        r#"
#include <cstdio>
#include <memory>
#include <string>
#include <type_traits>
#include <vector>
template <class K, class V> struct Wrap { K k; V v; };
template <class T> struct Buf { char data[sizeof(T)]; };
static_assert(std::is_empty<std::allocator<int>>::value, "allocator empty");
static_assert(std::is_nothrow_move_constructible<std::vector<int>>::value, "vec nothrow move");
int main() {
    Buf<Wrap<std::string, int>> b;
    std::printf("%d\n", (int)(sizeof(b) >= sizeof(Wrap<std::string, int>)));
    return 0;
}
"#,
    )?;
    assert_eq!(out, "1\n");
    common::assert_compile_error(
        r#"
#include <type_traits>
template <class T> struct Bad {
    static_assert(sizeof(T) == 0, "boom");
    T x;
};
int main() {
    return __cppbolt_is_nothrow_move_constructible<Bad<int>>() ? 1 : 0;
}
"#,
        "boom",
    )?;
    common::assert_compile_error(
        r#"
#include <type_traits>
template <class T> struct Bad {
    static_assert(sizeof(T) == 0, "boom");
    T x;
};
static_assert(std::is_nothrow_move_constructible<Bad<int>>::value, "ok");
int main() { return 0; }
"#,
        "boom",
    )
}

#[test]
fn qualified_call_skips_adl_pointee_instantiation() -> Result<(), String> {
    let out = common::run(
        r#"
#include <cstdio>
template <class T> struct Bad {
    static_assert(sizeof(T) == 0, "boom");
};
void g(void*) {}
int main() {
    Bad<int>* p = nullptr;
    ::g(p);
    std::printf("ok\n");
    return 0;
}
"#,
    )?;
    assert_eq!(out, "ok\n");
    Ok(())
}

#[test]
fn global_constexpr_and_nttp_fold_function_templates() -> Result<(), String> {
    let out = common::run(
        r#"
#include <cstdio>
#include <numeric>
constexpr auto g = std::gcd(12, 18);
static_assert(g == 6, "g");
static_assert(g_fwd == 24, "fwd");
constexpr int g_fwd = std::lcm(6, 8);
template <int N> struct S { int v = N; };
int main() {
    S<std::gcd(12, 18)> s;
    std::printf("%d\n", s.v);
    return 0;
}
"#,
    )?;
    assert_eq!(out, "6\n");

    let isolated = common::run(
        r#"
#include <cstdio>
#include <numeric>
#include <type_traits>
enum E { Z = 0, A = 1 };
template <int N> struct S { int v = N; };
template <auto N> struct AutoS {
    static_assert(std::is_same<decltype(N), long>::value, "auto long");
    int v = static_cast<int>(N);
};
template <E V> struct EnumS { int v = static_cast<int>(V); };
template <class T> constexpr T twice_only_nttp(T x) { return x * 2; }
template <class T> constexpr E make_e(T x) { return x == 0 ? Z : A; }
int main() {
    S<std::gcd(12L, 18L)> s_gcd;
    S<twice_only_nttp(3)> s_twice;
    AutoS<std::gcd(12L, 18L)> s_auto;
    EnumS<make_e(1)> s_enum;
    std::printf("%d:%d:%d:%d\n", s_gcd.v, s_twice.v, s_auto.v, s_enum.v);
    return 0;
}
"#,
    )?;
    assert_eq!(isolated, "6:6:6:1\n");
    Ok(())
}

#[test]
fn static_const_trait_error_propagates_at_runtime_use() -> Result<(), String> {
    common::assert_compile_error(
        r#"
#include <type_traits>
template <class T> struct Bad {
    static_assert(sizeof(T) == 0, "boom");
    T x;
};
int main() {
    return std::is_nothrow_move_constructible<Bad<int>>::value ? 1 : 0;
}
"#,
        "boom",
    )?;
    common::assert_compile_error(
        r#"
#include <type_traits>
template <class T> struct Bad {
    static_assert(sizeof(T) == 0, "boom");
    T x;
};
constexpr bool bad = __cppbolt_is_nothrow_move_constructible<Bad<int>>();
int main() { return bad ? 1 : 0; }
"#,
        "boom",
    )?;
    let out = common::run(
        r#"
#include <cstdio>
#include <type_traits>
struct Incomplete;
int get_runtime_val() { return 7; }
struct Holder {
    static const int k = get_runtime_val();
};
int main() {
    int x = std::is_constructible<Incomplete&>::value ? 1 : 0;
    std::printf("%d:%d\n", x, Holder::k);
    return 0;
}
"#,
    )?;
    assert_eq!(out, "0:7\n");
    Ok(())
}

#[test]
fn builtin_ctzg_and_mul_overflow() -> Result<(), String> {
    let out = common::run(
        r#"
#include <climits>
#include <cstdio>
#include <detail/bit/countr.h>
#include <memory>

static_assert(__builtin_ctzg(0u) == 32);
static_assert(__builtin_ctzg(1u) == 0);
static_assert(__builtin_ctzg(8u) == 3);
static_assert(__builtin_ctzg(0ULL) == 64);
static_assert(__builtin_ctzg(1ULL << 40) == 40);
static_assert(__builtin_ctzg(ULLONG_MAX) == 0);
static_assert(__builtin_ctzg(0u, -1) == -1);
static_assert(__builtin_ctzg(8u, -1) == 3);
static_assert(__builtin_ctzg(0ULL, 99) == 99);
static_assert(__builtin_ctzg(static_cast<unsigned char>(0)) == 32);
static_assert(__builtin_ctzg(static_cast<unsigned char>(0), 8) == 8);
static_assert(std::__countr_zero(static_cast<unsigned char>(0)) == 8);
static_assert(std::__countr_zero(static_cast<unsigned short>(0)) == 16);

template <class T>
constexpr bool mul_check(T a, T b, T expected_val, bool expected_ov) {
    T res;
    bool ov = __builtin_mul_overflow(a, b, std::addressof(res));
    return ov == expected_ov && res == expected_val;
}

constexpr bool test_mul_stmt(int a, int b, int expected_val, bool expected_ov) {
    int res = 0;
    bool ov = __builtin_mul_overflow(a, b, &res);
    return ov == expected_ov && res == expected_val;
}

static_assert(test_mul_stmt(6, 7, 42, false));
static_assert(mul_check<int>(6, 7, 42, false));
static_assert(mul_check<int>(INT_MAX, 2, -2, true));
static_assert(mul_check<int>(INT_MIN, -1, INT_MIN, true));
static_assert(mul_check<unsigned int>(6u, 7u, 42u, false));
static_assert(mul_check<unsigned int>(UINT_MAX, 2u, UINT_MAX - 1u, true));
static_assert(mul_check<long long>(6LL, 7LL, 42LL, false));
static_assert(mul_check<long long>(LLONG_MAX, 2LL, -2LL, true));
static_assert(mul_check<long long>(LLONG_MIN, -1LL, LLONG_MIN, true));
static_assert(mul_check<unsigned long long>(6ULL, 7ULL, 42ULL, false));
static_assert(mul_check<unsigned long long>(ULLONG_MAX, 2ULL, ULLONG_MAX - 1ULL, true));
static_assert(mul_check<unsigned long long>(ULLONG_MAX, ULLONG_MAX, 1ULL, true));

constexpr int mul_stmt_effect(int a, int b) {
    int res = 0;
    __builtin_mul_overflow(a, b, &res);
    return res;
}
static_assert(mul_stmt_effect(6, 7) == 42);

enum EB : bool { EB0 = 0, EB1 = 1 };

int main() {
    unsigned int u0 = 0u, u1 = 1u, u8 = 8u;
    unsigned long long ull0 = 0ULL, ull40 = 1ULL << 40, ullmax = ULLONG_MAX;
    unsigned char uc0 = 0;
    int side = 0;
    int ctz_side = __builtin_ctzg(u1, ++side);
    std::printf(
        "ctz:%d,%d,%d,%d,%d,%d,%d,%d,%d,%d,%d\n",
        __builtin_ctzg(u0),
        __builtin_ctzg(u1),
        __builtin_ctzg(u8),
        __builtin_ctzg(ull0),
        __builtin_ctzg(ull40),
        __builtin_ctzg(ullmax),
        __builtin_ctzg(u0, -1),
        __builtin_ctzg(u8, -1),
        __builtin_ctzg(uc0, 8),
        ctz_side,
        side
    );

    int ia = 6, ib = 7, imax = INT_MAX, imin = INT_MIN, two = 2, neg1 = -1;
    int ir1 = 0, ir2 = 0, ir3 = 0;
    bool io1 = __builtin_mul_overflow(ia, ib, &ir1);
    bool io2 = __builtin_mul_overflow(imax, two, std::addressof(ir2));
    bool io3 = __builtin_mul_overflow(imin, neg1, &ir3);

    unsigned int ua = 6u, ub = 7u, umax = UINT_MAX, utwo = 2u;
    unsigned int ur1 = 0u, ur2 = 0u;
    bool uo1 = __builtin_mul_overflow(ua, ub, &ur1);
    bool uo2 = __builtin_mul_overflow(umax, utwo, &ur2);

    long long lla = 6LL, llb = 7LL, llmax = LLONG_MAX, llmin = LLONG_MIN, lltwo = 2LL, llneg1 = -1LL;
    long long llr1 = 0LL, llr2 = 0LL, llr3 = 0LL;
    bool llo1 = __builtin_mul_overflow(lla, llb, &llr1);
    bool llo2 = __builtin_mul_overflow(llmax, lltwo, &llr2);
    bool llo3 = __builtin_mul_overflow(llmin, llneg1, &llr3);

    unsigned long long ulla = 6ULL, ullb = 7ULL, ulltwo = 2ULL;
    unsigned long long ullr1 = 0ULL, ullr2 = 0ULL, ullr3 = 0ULL;
    bool ullo1 = __builtin_mul_overflow(ulla, ullb, &ullr1);
    bool ullo2 = __builtin_mul_overflow(ullmax, ulltwo, &ullr2);
    bool ullo3 = __builtin_mul_overflow(ullmax, ullmax, &ullr3);

    unsigned long long cross_u64 = 0ULL;
    bool cross_ov = __builtin_mul_overflow(llmin, llneg1, &cross_u64);

    EB eb_res = EB0;
    bool eb_ov = __builtin_mul_overflow(2, 1, &eb_res);
    signed char sc_res = 0;
    bool sc_ov = __builtin_mul_overflow(16, 16, &sc_res);
    unsigned int neg_u_res = 0u;
    bool neg_u_ov = __builtin_mul_overflow(-1, 2, &neg_u_res);

    std::printf(
        "mul:%d:%d,%d:%d,%d:%d|%d:%u,%d:%u|%d:%lld,%d:%lld,%d:%lld|%d:%llu,%d:%llu,%d:%llu|%d:%llu|%d:%d,%d:%d,%d:%u\n",
        (int)io1, ir1,
        (int)io2, ir2,
        (int)io3, ir3,
        (int)uo1, ur1,
        (int)uo2, ur2,
        (int)llo1, llr1,
        (int)llo2, llr2,
        (int)llo3, llr3,
        (int)ullo1, ullr1,
        (int)ullo2, ullr2,
        (int)ullo3, ullr3,
        (int)cross_ov, cross_u64,
        (int)eb_ov, (int)eb_res,
        (int)sc_ov, (int)sc_res,
        (int)neg_u_ov, neg_u_res
    );
    return 0;
}
"#,
    )?;
    assert_eq!(
        out,
        "ctz:32,0,3,64,40,0,-1,3,8,0,1\nmul:0:42,1:-2,1:-2147483648|0:42,1:4294967294|0:42,1:-2,1:-9223372036854775808|0:42,1:18446744073709551614,1:1|0:9223372036854775808|1:0,1:0,1:4294967294\n"
    );

    common::assert_compile_error("int main() { return __builtin_ctzg(); }", "__builtin_ctzg")?;
    common::assert_compile_error(
        "int main() { return __builtin_ctzg(1u, 2, 3); }",
        "__builtin_ctzg",
    )?;
    common::assert_compile_error("int main() { return __builtin_ctzg(1); }", "__builtin_ctzg")?;
    common::assert_compile_error(
        "int main() { int r = 0; return __builtin_mul_overflow(1, 2); }",
        "__builtin_mul_overflow",
    )?;
    common::assert_compile_error(
        "int main() { int r = 0; return __builtin_mul_overflow(1, 2, &r, 4); }",
        "__builtin_mul_overflow",
    )?;
    common::assert_compile_error(
        "int main() { int r = 0; return __builtin_mul_overflow(1, 2, r); }",
        "__builtin_mul_overflow",
    )?;
    common::assert_compile_error(
        "int main() { const int r = 0; return __builtin_mul_overflow(1, 2, &r); }",
        "__builtin_mul_overflow",
    )?;
    Ok(())
}

#[test]
fn forward_constexpr_global_in_namespace_opens_prefixes() -> Result<(), String> {
    let out = common::run(
        r#"
#include <cstdio>
namespace ns {
template <class T>
constexpr T id(T x) { return x; }
static_assert(v == 7, "ns forward");
constexpr int v = id(7);
}
int main() {
    std::printf("%d\n", ns::v);
    return 0;
}
"#,
    )?;
    assert_eq!(out, "7\n");
    Ok(())
}

#[test]
fn assign_operator_reference_returns_value_and_lvalue() -> Result<(), String> {
    let out = common::run(
        r#"
#include <cstdio>
struct IntAssign {
    int pad;
    int v;
    int& operator=(int x) {
        v = x;
        return v;
    }
};
struct DoubleAssign {
    double v;
    double& operator=(double x) {
        v = x;
        return v;
    }
};
struct SelfAssign {
    int v;
    SelfAssign& operator=(int x) {
        v = x;
        return *this;
    }
};
int main() {
    IntAssign a{100, 0};
    int r = (a = 42) + 1;
    (a = 42) = 7;
    DoubleAssign d{0.0};
    double dr = (d = 2.5) + 0.5;
    SelfAssign s{0};
    (s = 3) = 9;
    std::printf("%d %d %d %.1f %d\n", r, a.pad, a.v, dr, s.v);
    return 0;
}
"#,
    )?;
    assert_eq!(out, "43 100 7 3.0 9\n");
    Ok(())
}

#[test]
fn constexpr_builtin_mul_overflow_member_targets() -> Result<(), String> {
    let out = common::run(
        r#"
#include <cstdio>
struct S {
    int f;
};
constexpr bool write_dot() {
    S s{0};
    return !__builtin_mul_overflow(6, 7, &s.f) && s.f == 42;
}
constexpr bool write_arrow() {
    S s{0};
    S* p = &s;
    return !__builtin_mul_overflow(7, 8, &p->f) && s.f == 56;
}
static_assert(write_dot());
static_assert(write_arrow());
int main() {
    std::printf("%d %d\n", write_dot() ? 1 : 0, write_arrow() ? 1 : 0);
    return 0;
}
"#,
    )?;
    assert_eq!(out, "1 1\n");
    Ok(())
}

#[test]
fn builtin_mul_overflow_nested_and_constexpr_member_shapes() -> Result<(), String> {
    let out = common::run(
        r#"
#include <cstdio>
struct S {
    int f = 7;
    int g;
};
struct Inner {
    int x;
    int y;
};
struct Outer {
    Inner in;
    int z;
};
struct T {
    int a;
    int b;
    constexpr T(int x) : a(x), b(x * 10) {}
};
constexpr int read_default() {
    S s{};
    return s.f;
}
constexpr int read_partial() {
    S s{1};
    return s.g;
}
constexpr int read_ctor() {
    T t{3};
    return t.b;
}
constexpr int read_nested() {
    Outer o{{1, 2}, 3};
    return o.in.y * 10 + o.z;
}
constexpr bool mul_by_value(S s) {
    return !__builtin_mul_overflow(6, 7, &s.g) && s.g == 42;
}
constexpr bool mul_pointer(S* p) {
    return !__builtin_mul_overflow(6, 7, &p->g) && p->g == 42;
}
constexpr bool mul_nested() {
    Outer o{};
    return !__builtin_mul_overflow(6, 7, &o.in.y) && o.in.y == 42;
}
constexpr bool mul_array() {
    S a[2]{{7, 0}, {7, 0}};
    return !__builtin_mul_overflow(6, 7, &a[1].g) && a[1].g == 42 && a[0].g == 0;
}
static_assert(read_default() == 7);
static_assert(read_partial() == 0);
static_assert(mul_by_value(S{7, 0}));
static_assert(mul_nested());
static_assert(mul_array());
constexpr bool top_pointer() {
    S s{7, 0};
    return mul_pointer(&s) && s.g == 42;
}
static_assert(top_pointer());
int main() {
    int r3 = 0;
    int arr[2] = {0, 0};
    bool outer = __builtin_mul_overflow(6, 7, &arr[__builtin_mul_overflow(2, 2, &r3) ? 0 : 1]);
    int rs = 0;
    bool outer_b = __builtin_mul_overflow(6, __builtin_mul_overflow(2, 2, &r3) ? 7 : 8, &rs);
    std::printf("%d %d %d %d %d %d %d %d %d\n", read_default(), read_ctor(), read_nested(),
                mul_by_value(S{7, 0}) ? 1 : 0, top_pointer() ? 1 : 0, (int)outer, arr[1],
                (int)outer_b, rs);
    return 0;
}
"#,
    )?;
    assert_eq!(out, "7 30 23 1 1 0 42 0 48\n");
    Ok(())
}

#[test]
fn lcm_overflow_wraps_when_hardening_disabled() -> Result<(), String> {
    let out = common::run(
        r#"
#include <climits>
#include <cstdio>
#include <numeric>
int main() {
    int a = INT_MAX;
    int b = INT_MAX - 1;
    int expected = static_cast<int>(
        static_cast<unsigned int>(a) * static_cast<unsigned int>(b));
    int got = std::lcm(a, b);
    std::printf("%d\n", got == expected ? 1 : 0);
    return 0;
}
"#,
    )?;
    assert_eq!(out, "1\n");
    Ok(())
}

#[test]
fn constexpr_ctor_overloads_nsdmi_ref_and_default_init() -> Result<(), String> {
    let out = common::run(
        r#"
#include <cstdio>
struct U {
    int a;
    double b;
    constexpr U(double x) : a(-1), b(x) {}
    constexpr U(int x) : a(x), b(1.5) {}
};
struct D {
    int a = 5;
    constexpr D() = default;
};
struct R {
    int& r;
};
struct M {
    int f = 7;
    int g;
};
constexpr int pick_int() {
    U u{3};
    return u.a;
}
constexpr int read_defaulted_nsdmi() {
    D d{};
    return d.a;
}
constexpr int read_ref_member() {
    int x = 5;
    R r{x};
    return r.r;
}
constexpr int read_init_sibling() {
    M m;
    return m.f;
}
static_assert(pick_int() == 3);
static_assert(read_defaulted_nsdmi() == 5);
static_assert(read_ref_member() == 5);
static_assert(read_init_sibling() == 7);
int main() {
    std::printf("%d %d %d %d\n", pick_int(), read_defaulted_nsdmi(),
                read_ref_member(), read_init_sibling());
    return 0;
}
"#,
    )?;
    assert_eq!(out, "3 5 5 7\n");
    common::assert_compile_error(
        r#"
struct M {
    int f = 7;
    int g;
};
constexpr int read_uninit() {
    M m;
    return m.g;
}
static_assert(read_uninit() == 0);
int main() { return 0; }
"#,
        "not a constant expression",
    )?;
    Ok(())
}

#[test]
fn constexpr_pointer_shadowing_const_pointee_and_mul_overflow_const() -> Result<(), String> {
    let out = common::run(
        r#"
#include <cstdio>
struct S {
    int v;
};
struct R {
    int& r;
};
constexpr int shadow_struct(S* p) {
    S s{99};
    p->v = 42;
    return s.v + p->v;
}
constexpr int shadow_int(S* p) {
    int s = 99;
    p->v = 11;
    return s + p->v;
}
constexpr int caller_shadow() {
    S s{1};
    int a = shadow_struct(&s);
    int b = shadow_int(&s);
    return a * 1000 + b * 10 + (s.v == 11 ? 1 : 0);
}
constexpr int read_const_ptr(const S* p) {
    return p->v;
}
constexpr int call_const_ptr() {
    S s{7};
    return read_const_ptr(&s) + s.v;
}
constexpr int const_ptr_mul_overflow() {
    int res = 0;
    int* const p = &res;
    bool ov = __builtin_mul_overflow(2, 3, p);
    return ov ? -1 : res;
}
constexpr int ref_member_alias() {
    int x = 5;
    R r{x};
    r.r = 9;
    return x;
}
static_assert(caller_shadow() == 141 * 1000 + 110 * 10 + 1);
static_assert(call_const_ptr() == 14);
static_assert(const_ptr_mul_overflow() == 6);
static_assert(ref_member_alias() == 9);
int main() {
    int res = 0;
    int* const p = &res;
    bool ov = __builtin_mul_overflow(2, 3, p);
    std::printf("%d %d %d %d %d\n", caller_shadow(), call_const_ptr(),
                const_ptr_mul_overflow(), ov ? -1 : res, ref_member_alias());
    return 0;
}
"#,
    )?;
    assert_eq!(out, "142101 14 6 6 9\n");
    common::assert_compile_error(
        r#"
constexpr bool bad_const_target() {
    const int r = 0;
    return __builtin_mul_overflow(2, 3, &r);
}
static_assert(!bad_const_target());
int main() { return 0; }
"#,
        "__builtin_mul_overflow",
    )?;
    common::assert_compile_error(
        r#"
struct Huge {
    int a[2000000];
};
constexpr int boom() {
    Huge h{};
    return h.a[0];
}
static_assert(boom() == 0);
int main() { return 0; }
"#,
        "not a constant expression",
    )?;
    Ok(())
}

#[test]
fn constexpr_ref_shadow_void_assign_addr_partial_array_and_nested_ptr() -> Result<(), String> {
    let out = common::run(
        r#"
#include <cstdio>
struct M {
    int f = 7;
    int g;
};
struct R {
    int& r;
};
struct Inner {
    int y;
};
struct Outer {
    Inner in;
};
struct Mut {
    mutable int x;
};
constexpr int partial_struct_array() {
    M a[2]{{1, 2}};
    return a[1].f * 10 + a[1].g;
}
constexpr bool mul_ref_member() {
    int x = 0;
    R s{x};
    return !__builtin_mul_overflow(6, 7, &s.r) && x == 42;
}
constexpr int set_nested(Outer* p) {
    p->in.y = 42;
    return p->in.y;
}
constexpr int call_nested() {
    Outer o{{0}};
    return set_nested(&o) + o.in.y;
}
constexpr bool mul_mutable_member() {
    const Mut s{0};
    return !__builtin_mul_overflow(2, 3, &s.x) && s.x == 6;
}
static_assert(partial_struct_array() == 70);
static_assert(mul_ref_member());
static_assert(call_nested() == 84);
static_assert(mul_mutable_member());
int main() {
    std::printf("%d %d %d %d\n", partial_struct_array(), mul_ref_member() ? 1 : 0,
                call_nested(), mul_mutable_member() ? 1 : 0);
    return 0;
}
"#,
    )?;
    assert_eq!(out, "70 1 84 1\n");
    common::assert_compile_error(
        r#"
struct R { int& r; };
constexpr int f() {
    int x = 5;
    R s{x};
    {
        int x = 99;
        s.r = 10;
        return x;
    }
}
static_assert(f() == 10);
int main() { return 0; }
"#,
        "static assertion failed",
    )?;
    common::assert_compile_error(
        r#"
struct Y { void operator=(int) {} };
int main() {
    Y y;
    auto p = &(y = 1);
    (void)p;
    return 0;
}
"#,
        "void",
    )?;
    common::assert_compile_error(
        r#"
struct C { const int x; };
constexpr bool bad() {
    C c{0};
    return __builtin_mul_overflow(2, 3, &c.x);
}
static_assert(!bad());
int main() { return 0; }
"#,
        "__builtin_mul_overflow",
    )?;
    let shadow_struct_ok = common::run(
        r#"
struct S { int x; };
struct R { int& r; };
constexpr int f() {
    S s{1};
    R a{s.x};
    {
        S s{99};
        a.r = 10;
        return s.x;
    }
}
static_assert(f() == 99);
int main() { return 0; }
"#,
    )?;
    assert_eq!(shadow_struct_ok, "");
    let extra = common::run(
        r#"
#include <cstdio>
struct R { int& r; };
struct Mut { mutable int x; };
constexpr bool mul_const_struct_ref() {
    int x = 0;
    const R s{x};
    return !__builtin_mul_overflow(2, 3, &s.r) && x == 6;
}
constexpr void write_mut(const Mut* p) {
    p->x = 12;
}
constexpr int call_write_mut() {
    Mut m{0};
    write_mut(&m);
    return m.x;
}
constexpr void write_ref_member(R* p) {
    p->r = 21;
}
constexpr int call_write_ref_member() {
    int x = 0;
    R r{x};
    write_ref_member(&r);
    return x;
}
static_assert(mul_const_struct_ref());
static_assert(call_write_mut() == 12);
static_assert(call_write_ref_member() == 21);
int main() {
    std::printf("%d %d %d\n", mul_const_struct_ref() ? 1 : 0,
                call_write_mut(), call_write_ref_member());
    return 0;
}
"#,
    )?;
    assert_eq!(extra, "1 12 21\n");
    Ok(())
}

#[test]
fn constexpr_ext_ref_isolation_nested_mutable_and_by_value_assign() -> Result<(), String> {
    let out = common::run(
        r#"
#include <cstdio>
struct R {
    int& r;
};
constexpr int touch_local_x(R* p) {
    int x = 99;
    return p->r >= 0 ? x : 0;
}
constexpr int caller_x_preserved() {
    int x = 1;
    R r{x};
    int local = touch_local_x(&r);
    return x * 1000 + local;
}
struct InnerMut {
    mutable int m;
};
struct OuterMut {
    InnerMut in;
};
constexpr void write_nested_mut(const OuterMut* p) {
    p->in.m = 33;
}
constexpr int call_nested_mut() {
    OuterMut o{{0}};
    write_nested_mut(&o);
    return o.in.m;
}
struct Pair {
    int x;
};
constexpr bool write_second_alias(const Pair* p, Pair* q) {
    return p->x == 0 && !__builtin_mul_overflow(2, 3, &q->x);
}
constexpr int call_second_alias() {
    Pair s{0};
    bool ok = write_second_alias(&s, &s);
    return ok ? s.x : -1;
}
struct ByValAssign {
    int v;
    ByValAssign operator=(int x) {
        v = x;
        return ByValAssign{x + 100};
    }
};
static_assert(caller_x_preserved() == 1099);
static_assert(call_nested_mut() == 33);
static_assert(call_second_alias() == 6);
int main() {
    ByValAssign s{0};
    int temp_v = (s = 5).v;
    std::printf("%d %d %d %d %d\n", caller_x_preserved(), call_nested_mut(),
                call_second_alias(), temp_v, s.v);
    return 0;
}
"#,
    )?;
    assert_eq!(out, "1099 33 6 105 5\n");
    let shadow_ptr_ok = common::run(
        r#"
struct S { int x; };
constexpr int f() {
    S s{1};
    S* p = &s;
    {
        S s{99};
        return p->x;
    }
}
static_assert(f() == 1);
int main() { return 0; }
"#,
    )?;
    assert_eq!(shadow_ptr_ok, "");
    Ok(())
}

#[test]
fn constexpr_ref_ptr_aliasing_byval_ref_writeback_and_const_outer_ptr() -> Result<(), String> {
    let out = common::run(
        r#"
#include <cstdio>
struct Pair {
    int x;
};
constexpr int ptr_and_const_ref(Pair* q, const Pair& p) {
    q->x = 42;
    return p.x;
}
constexpr int ref_and_ref(Pair& a, Pair& b) {
    a.x = 7;
    b.x += 5;
    return a.x;
}
constexpr int call_aliasing() {
    Pair s{1};
    int r1 = ptr_and_const_ref(&s, s);
    int r2 = ref_and_ref(s, s);
    return r1 * 100 + r2 * 10 + (s.x == 12 ? 1 : 0);
}
struct R {
    int& r;
};
constexpr void set_byval_ref(R r) {
    r.r = 42;
}
constexpr int call_byval_ref() {
    int x = 0;
    R r{x};
    set_byval_ref(r);
    return x;
}
struct OuterPtr {
    int* p;
};
constexpr int mul_through_const_outer_ptr() {
    int x = 0;
    const OuterPtr o{&x};
    bool ov = __builtin_mul_overflow(6, 7, o.p);
    return ov ? -1 : x;
}
static_assert(call_aliasing() == 4321);
static_assert(call_byval_ref() == 42);
static_assert(mul_through_const_outer_ptr() == 42);
int main() {
    std::printf("%d %d %d\n", call_aliasing(), call_byval_ref(),
                mul_through_const_outer_ptr());
    return 0;
}
"#,
    )?;
    assert_eq!(out, "4321 42 42\n");
    common::assert_compile_error(
        r#"
int main() {
    int x = 0;
    x = {3.14};
    return x;
}
"#,
        "narrowing",
    )?;
    Ok(())
}

#[test]
fn constexpr_arena_shadowing_aliasing_and_member_edges() -> Result<(), String> {
    let out = common::run(
        r#"
#include <cstdio>
struct S {
    int x;
};
struct R {
    int& r;
};
struct Pair {
    int x;
};
struct F {
    double d = 1.5;
    constexpr F() {}
};
struct PR {
    int*& p;
};
struct InnerMut {
    mutable int a[2];
};
struct OuterMut {
    InnerMut in;
};
struct M {
    int f = 7;
    int g;
};

constexpr int shadow_ptr() {
    S s{1};
    S* p = &s;
    {
        S s{99};
        return p->x + (s.x - 99);
    }
}
constexpr int shadow_ref_scalar() {
    int x = 5;
    R r{x};
    {
        int x = 99;
        r.r = 10;
        return x;
    }
}
constexpr int shadow_ref_outer_updated() {
    int x = 5;
    R r{x};
    {
        int x = 99;
        (void)x;
        r.r = 10;
    }
    return x;
}
constexpr int shadow_ref_struct() {
    S s{1};
    R a{s.x};
    {
        S s{99};
        a.r = 10;
        return s.x;
    }
}
constexpr int shadow_ref_struct_outer_updated() {
    S s{1};
    R a{s.x};
    {
        S s{99};
        a.r = 10;
        if (s.x != 99) return -1;
    }
    return s.x;
}
constexpr int alias_ptr_const_ref(Pair* q, const Pair& p) {
    q->x = 42;
    return p.x;
}
constexpr int alias_const_ptr_ptr(const Pair* p, Pair* q) {
    q->x = 17;
    return p->x;
}
constexpr int call_aliases() {
    Pair s{0};
    return alias_ptr_const_ref(&s, s) * 100 + alias_const_ptr_ptr(&s, &s);
}
constexpr void set_elem(Pair* p) {
    p->x = 55;
}
constexpr int call_array_elem_ptr() {
    Pair arr[2]{{1}, {2}};
    set_elem(&arr[1]);
    return arr[0].x * 100 + arr[1].x;
}
constexpr int call_ptr_ref_member() {
    int a = 1;
    int b = 9;
    int* p = &a;
    PR pr{p};
    pr.p = &b;
    return *p;
}
constexpr void write_nested_mut_arr(const OuterMut* p) {
    p->in.a[1] = 33;
}
constexpr int call_nested_mut_arr() {
    OuterMut o{{{0, 0}}};
    write_nested_mut_arr(&o);
    return o.in.a[1];
}
constexpr int read_init_sibling() {
    M m;
    return m.f;
}

static_assert(shadow_ptr() == 1);
static_assert(shadow_ref_scalar() == 99);
static_assert(shadow_ref_outer_updated() == 10);
static_assert(shadow_ref_struct() == 99);
static_assert(shadow_ref_struct_outer_updated() == 10);
static_assert(call_aliases() == 4217);
static_assert(call_array_elem_ptr() == 155);
static_assert(F{}.d == 1.5);
static_assert(call_ptr_ref_member() == 9);
static_assert(call_nested_mut_arr() == 33);
static_assert(read_init_sibling() == 7);

int main() {
    std::printf("%d %d %d %d %d %d %d %d %d %d\n", shadow_ptr(),
                shadow_ref_scalar(), shadow_ref_outer_updated(),
                shadow_ref_struct(), shadow_ref_struct_outer_updated(),
                call_aliases(), call_array_elem_ptr(),
                call_ptr_ref_member(), call_nested_mut_arr(),
                read_init_sibling());
    return 0;
}
"#,
    )?;
    assert_eq!(out, "1 99 10 99 10 4217 155 9 33 7\n");
    common::assert_compile_error(
        r#"
constexpr int uninit_scalar() {
    int x;
    return x;
}
static_assert(uninit_scalar() == 0);
int main() { return 0; }
"#,
        "not a constant expression",
    )?;
    common::assert_compile_error(
        r#"
struct M {
    int f = 7;
    int g;
};
constexpr int uninit_member() {
    M m;
    return m.g;
}
static_assert(uninit_member() == 0);
int main() { return 0; }
"#,
        "not a constant expression",
    )?;
    common::assert_compile_error(
        r#"
struct Pair {
    int x;
};
constexpr int bad_write(const Pair* p, Pair* q) {
    (void)q;
    p->x = 5;
    return p->x;
}
constexpr int caller() {
    Pair s{0};
    return bad_write(&s, &s);
}
static_assert(caller() == 5);
int main() { return 0; }
"#,
        "const-qualified",
    )?;
    Ok(())
}

#[test]
fn audit_fixes_stdlib_and_streams() -> Result<(), String> {
    let out = common::run(
        r#"
#include <cstdint>
#include <iostream>
#include <sstream>
#include <stdexcept>
#include <string>

int main() {
    // Self-append past initial capacity must not read freed memory.
    std::string s = "abcdefgh";
    s += s;
    s.append(s.data(), s.size());

    // Overflow-safe substr / find / append / erase.
    bool erase_threw = false;
    try {
        std::string t = "abc";
        t.erase(100, 1);
    } catch (const std::out_of_range&) {
        erase_threw = true;
    }
    auto sub = std::string("abc").substr(2, SIZE_MAX - 1);
    auto found = std::string("abc").find("xy", std::string::npos);

    // copyfmt self-assignment must not use-after-free.
    std::ostringstream oss;
    oss.iword(0) = 42;
    oss.copyfmt(oss);

    // istringstream::str(...) must reset read cursor to 0.
    std::istringstream iss("hello");
    std::string w1, w2;
    iss >> w1;
    iss.clear();
    iss.str("world");
    iss >> w2;

    // Out-of-range seekp must fail cleanly.
    std::ostringstream out_s("hi");
    out_s.seekp(100);
    bool bad_hi = out_s.fail();
    out_s.clear();
    out_s.seekp(-100, std::ios_base::end);
    bool bad_lo = out_s.fail();

    std::cout << s.size() << " " << erase_threw << " " << sub << " "
              << (found == std::string::npos) << " " << oss.iword(0) << " "
              << w1 << " " << w2 << " " << bad_hi << " " << bad_lo << "\n";
    return 0;
}
"#,
    )?;
    assert_eq!(out, "32 1 c 1 42 hello world 1 1\n");
    Ok(())
}

#[test]
fn audit_fixes_codegen_and_frontend() -> Result<(), String> {
    let out = common::run(
        r#"
#include <initializer_list>
#include <iostream>

struct A { int a = 1; };
struct B {
    int b = 7;
    int f() { return b; }
};
struct D : A, B {};

struct V { int v = 9; };
struct DV : virtual V {};

struct Pair {
    int x;
    Pair(int a, int b) : x(a * 10 + b) {}
    Pair(std::initializer_list<int> il) : x((int)il.size()) {}
};

template <typename T>
const char* fn_name() { return __func__; }

struct Cmp {
    static constexpr int x = 1;
    static constexpr int y = 2;
    int f(int a = x < y, int b = y > x) { return a * 10 + b; }
};

struct S { int x, y; };
constexpr S make_s(int a, int b) {
    S s{a, b};
    return s;
}
constexpr int sum_s() {
    S s = make_s(3, 4);
    return s.x + s.y;
}
static_assert(sum_s() == 7);

int main() {
    D d;
    DV* np = nullptr;
    V* vp = np;
    Pair p_paren(2, 5);
    Pair p_brace{2, 5};
    const char16_t* u16 = u"";
    const char* after_u16 = "ok";
    const char* thrown = nullptr;
    try {
        (true ? throw (const char*)"boom" : 0);
    } catch (const char* msg) {
        thrown = msg;
    }
    Cmp c;
    std::cout << d.B::f() << " "
              << (vp == nullptr) << " "
              << p_paren.x << " " << p_brace.x << " "
              << (fn_name<int>() != fn_name<double>()) << " "
              << (u16[0] == 0) << " " << after_u16 << " "
              << thrown << " "
              << c.f() << "\n";
    return 0;
}
"#,
    )?;
    assert_eq!(out, "7 1 25 2 1 1 ok boom 11\n");
    Ok(())
}

#[test]
fn audit_fixes_ios_and_iostream_headers() -> Result<(), String> {
    let out = common::run(
        r#"
#include <iostream>
#include <locale>

int main() {
    std::locale prev = std::locale::global(std::locale::classic());
    std::locale cur;

    const auto& ct = std::use_facet<std::ctype<char>>(cur);
    auto alpha_or_digit = static_cast<std::ctype<char>::mask>(
        std::ctype<char>::alpha | std::ctype<char>::digit);
    bool is_a = ct.is(alpha_or_digit, 'a');
    bool is_7 = ct.is(alpha_or_digit, '7');
    bool is_sp = ct.is(alpha_or_digit, ' ');

    const char src[] = "hi";
    char dst[3] = {};
    const char* w_ret = ct.widen(src, src + 2, dst);
    const char* n_ret = ct.narrow(dst, dst + 2, '?', dst);

    std::cout << (prev == cur) << " "
              << is_a << is_7 << is_sp << " "
              << (w_ret == src + 2) << (n_ret == dst + 2) << " "
              << std::cout.iword(-1) << " "
              << (std::cout.pword(-1) == nullptr) << " "
              << (&std::wclog != nullptr) << "\n";
    return 0;
}
"#,
    )?;
    assert_eq!(out, "1 110 11 0 1 1\n");
    Ok(())
}

#[test]
fn audit_fixes_virtual_bases_and_rtti() -> Result<(), String> {
    let out = common::run(
        r#"#include <cstdio>
#include <typeinfo>
static int v_ctors = 0, v_dtors = 0;
struct V { int x = 7; V() { ++v_ctors; } ~V() { ++v_dtors; } };
struct M : virtual V { int m = 2; };
struct D : virtual M { int d = 3; };
struct A { virtual ~A() {} };
struct B { virtual ~B() {} };
struct NonPoly { int n; };
int main() {
    { D d; std::printf("v=%d,%d ", d.x, v_ctors); }
    std::printf("dt=%d ", v_dtors);
    A* np = nullptr;
    try { (void)typeid(*np); std::printf("nt "); }
    catch (const std::bad_typeid& e) { std::printf("ti=%s ", e.what()); }
    A a;
    std::printf("cc=%d,%d ", dynamic_cast<B*>(&a) == nullptr, dynamic_cast<NonPoly*>(&a) == nullptr);
    try { (void)dynamic_cast<NonPoly&>(a); std::printf("nr "); }
    catch (const std::bad_cast&) { std::printf("bc=1"); }
    return 0;
}"#,
    )?;
    assert_eq!(out, "v=7,1 dt=1 ti=std::bad_typeid cc=1,1 bc=1");

    let no_header = common::run(
        r#"#include <cstdio>
#include <exception>
struct A { virtual ~A() {} };
int main() {
    A* np = nullptr;
    try { (void)typeid(*np); std::printf("no-throw"); }
    catch (const std::exception& e) { std::printf("%s", e.what()); }
    return 0;
}"#,
    )?;
    assert_eq!(no_header, "std::bad_typeid");

    for bad in [
        "struct B { virtual ~B() {} }; struct D : B {}; int main() { B b; (void)dynamic_cast<D*>(b); }",
        "struct B { virtual ~B() {} }; struct D : B {}; int main() { B* b = nullptr; (void)dynamic_cast<D&>(b); }",
        "struct B { virtual ~B() {} }; struct D : B {}; int main() { B b; (void)dynamic_cast<D>(b); }",
    ] {
        assert!(cppbolt::compile(bad).is_err(), "expected error for: {bad}");
    }
    Ok(())
}

#[test]
fn audit_fixes_traits_wchar_sstream_and_locale() -> Result<(), String> {
    let out = common::run(
        r#"#include <cstdio>
#include <cwchar>
#include <ios>
#include <sstream>
#include <type_traits>
#include <utility>
namespace myns { struct pair { int a; int b; }; }
struct VV {};
struct DV : virtual VV {};
struct U1 : std::locale::facet { U1() {} static std::locale::id id; }; std::locale::id U1::id;
struct U2 : std::locale::facet { U2() {} static std::locale::id id; }; std::locale::id U2::id;
struct U3 : std::locale::facet { U3() {} static std::locale::id id; }; std::locale::id U3::id;
struct U4 : std::locale::facet { U4() {} static std::locale::id id; }; std::locale::id U4::id;
struct U5 : std::locale::facet { U5() {} static std::locale::id id; }; std::locale::id U5::id;
struct U6 : std::locale::facet { U6() {} static std::locale::id id; }; std::locale::id U6::id;
struct U7 : std::locale::facet { U7() {} static std::locale::id id; }; std::locale::id U7::id;
struct U8 : std::locale::facet { U8() {} static std::locale::id id; }; std::locale::id U8::id;
struct U9 : std::locale::facet { U9() {} static std::locale::id id; }; std::locale::id U9::id;
struct U10 : std::locale::facet { U10() {} static std::locale::id id; }; std::locale::id U10::id;
struct U11 : std::locale::facet { U11() {} static std::locale::id id; }; std::locale::id U11::id;
struct U12 : std::locale::facet { U12() {} static std::locale::id id; }; std::locale::id U12::id;
struct U13 : std::locale::facet { U13() {} static std::locale::id id; }; std::locale::id U13::id;
int main() {
    wchar_t wa = (wchar_t)0x7fffffff, wb = (wchar_t)-1;
    std::printf("wc=%d ", std::wmemcmp(&wa, &wb, 1) == (wa < wb ? -1 : 1));
    std::printf("tr=%d%d%d%d ",
        (int)std::is_trivially_copyable_v<myns::pair>,
        (int)std::is_standard_layout_v<DV>,
        (int)std::is_trivially_copyable_v<DV>,
        (int)std::is_trivially_default_constructible_v<DV>);
    std::stringstream ss("abcdef");
    auto bad_cur = ss.rdbuf()->pubseekoff(0, std::ios_base::cur);
    ss.rdbuf()->pubseekoff(2, std::ios_base::beg);
    ss.put('Z');
    std::printf("ss=%d,%s ", bad_cur == std::streampos(-1), ss.str().c_str());
    std::locale loc = std::locale::classic();
    loc = std::locale(loc, new U1); loc = std::locale(loc, new U2);
    loc = std::locale(loc, new U3); loc = std::locale(loc, new U4);
    loc = std::locale(loc, new U5); loc = std::locale(loc, new U6);
    loc = std::locale(loc, new U7); loc = std::locale(loc, new U8);
    loc = std::locale(loc, new U9); loc = std::locale(loc, new U10);
    loc = std::locale(loc, new U11); loc = std::locale(loc, new U12);
    try { loc = std::locale(loc, new U13); std::printf("f=0"); }
    catch (const std::runtime_error&) { std::printf("f=1"); }
    return 0;
}"#,
    )?;
    assert_eq!(out, "wc=1 tr=1000 ss=1,abZdef f=1");
    Ok(())
}
