//! `<cstring>`, `<string.h>`, bulk-memory, and array `const_cast` tests on WebAssembly.

use crate::common::run;

#[test]
fn string_h_memory_and_copy_functions() -> Result<(), String> {
    let out = run(r#"#include <string.h>
#include <cstdio>

int main() {
    char buf[16];
    memset(buf, 'a', sizeof(buf));
    memset(buf, 0x1ff, 3);
    memset(buf, 'z', 0);
    std::printf("memset:%d:%d:%d\n",
                (unsigned char)buf[0],
                (unsigned char)buf[2],
                buf[3]);

    const char* src = "hello";
    void* mr = memcpy(buf, src, 6);
    memcpy(buf, "XXXXX", 0);
    std::printf("memcpy:%d:%s\n", mr == buf, buf);

    char ov1[] = "abcdef";
    memmove(ov1 + 2, ov1, 4);
    char ov2[] = "abcdef";
    memmove(ov2, ov2 + 2, 4);
    memmove(ov2, ov2, 6);
    memmove(ov2, ov1, 0);
    std::printf("memmove:%s:%s\n", ov1, ov2);

    unsigned char hi[2] = { 0x80, 0x00 };
    unsigned char lo[2] = { 0x7f, 0x00 };
    std::printf("memcmp:%d:%d:%d:%d\n",
                memcmp(hi, lo, 1) > 0,
                memcmp(lo, hi, 1) < 0,
                memcmp(hi, lo, 0) == 0,
                memcmp("abc", "abc", 3) == 0);

    char dst[16];
    char* cr = strcpy(dst, "hi");
    std::printf("strcpy:%d:%s:%zu\n", cr == dst, dst, strlen(dst));

    memset(dst, 'Q', sizeof(dst));
    strncpy(dst, "ab", 5);
    std::printf("strncpy_pad:%c:%c:%d:%d:%d:%c\n",
                dst[0], dst[1], dst[2], dst[3], dst[4], dst[5]);

    memset(dst, 'Q', sizeof(dst));
    strncpy(dst, "abcdef", 3);
    strncpy(dst, "zzz", 0);
    std::printf("strncpy_trunc:%c:%c:%c:%c\n", dst[0], dst[1], dst[2], dst[3]);

    strcpy(dst, "foo");
    strcat(dst, "bar");
    strncat(dst, "12345", 2);
    strncat(dst, "XYZ", 0);
    std::printf("cat:%s:%zu\n", dst, strlen(dst));

    return 0;
}"#)?;
    assert_eq!(
        out,
        "memset:255:255:97\n\
         memcpy:1:hello\n\
         memmove:ababcd:cdefef\n\
         memcmp:1:1:1:1\n\
         strcpy:1:hi:2\n\
         strncpy_pad:a:b:0:0:0:Q\n\
         strncpy_trunc:a:b:c:Q\n\
         cat:foobar12:8\n"
    );
    Ok(())
}

#[test]
fn string_h_compare_search_tokenize_and_strerror() -> Result<(), String> {
    let out = run(r#"#include <string.h>
#include <errno.h>
#include <cstdio>

int main() {
    const char hi[] = { (char)0x80, '\0' };
    const char lo[] = { (char)0x7f, '\0' };
    std::printf("cmp:%d:%d:%d:%d:%d:%d\n",
                strcmp(hi, lo) > 0,
                strcmp(lo, hi) < 0,
                strcmp("", "") == 0,
                strncmp(hi, lo, 1) > 0,
                strncmp("abX", "abY", 2) == 0,
                strncmp("a", "b", 0) == 0);

    std::printf("strcoll:%d\n", strcoll("abc", "abd") < 0);

    char xf[8];
    memset(xf, 'Z', sizeof(xf));
    size_t x0 = strxfrm(NULL, "hello", 0);
    size_t x1 = strxfrm(xf, "hello", 3);
    char xf2[8];
    size_t x2 = strxfrm(xf2, "hi", 8);
    std::printf("strxfrm:%zu:%zu:%zu:%s:%c\n", x0, x1, x2, xf2, xf[3]);

    unsigned char raw[4] = { 0x01, 0xff, 0x02, 0xff };
    const void* cm = memchr((const void*)raw, 0x1ff, 4);
    void* mm = memchr((void*)raw, 0xff, 4);
    std::printf("memchr:%d:%d:%d:%d\n",
                cm == raw + 1,
                mm == raw + 1,
                memchr(raw, 0xff, 0) == NULL,
                memchr(raw, 0x42, 4) == NULL);

    char s[] = "hello world";
    const char* cs = s;
    std::printf("strchr:%d:%d:%d:%d\n",
                strchr(cs, 'l') == cs + 2,
                strchr(s, '\0') == s + 11,
                strchr(cs, 'z') == NULL,
                strchr(s, 'o') == s + 4);

    std::printf("strrchr:%d:%d:%d:%d\n",
                strrchr(cs, 'l') == cs + 9,
                strrchr(s, '\0') == s + 11,
                strrchr(cs, 'z') == NULL,
                strrchr(s, 'h') == s);

    std::printf("strpbrk:%d:%d:%d\n",
                strpbrk(cs, "xw") == cs + 6,
                strpbrk(s, "") == NULL,
                strpbrk(cs, "xyz") == NULL);

    std::printf("spn:%zu:%zu\n",
                strcspn("abc123", "0123456789"),
                strspn("123abc", "0123456789"));

    std::printf("strstr:%d:%d:%d:%d\n",
                strstr(cs, "wor") == cs + 6,
                strstr(s, "") == s,
                strstr(cs, "xyz") == NULL,
                strstr("aaab", "aab") != NULL);

    char tokbuf[] = ",,alpha,,beta,gamma,";
    char* t = strtok(tokbuf, ",");
    std::printf("strtok:");
    while (t != NULL) {
        std::printf("%s|", t);
        t = strtok(NULL, ",");
    }
    char empty[] = ",,,";
    std::printf("%d\n", strtok(empty, ",") == NULL);

    const char* e0 = strerror(0);
    const char* ed = strerror(EDOM);
    const char* er = strerror(ERANGE);
    const char* ei = strerror(EILSEQ);
    const char* ep = strerror(12345);
    const char* en = strerror(-7);
    std::printf("strerror:%d:%d:%d:%d:%d:%d\n",
                e0 && e0[0] != '\0',
                ed && ed[0] != '\0',
                er && er[0] != '\0',
                ei && ei[0] != '\0',
                ep && ep[0] != '\0',
                en && en[0] != '\0');

    return 0;
}"#)?;
    assert_eq!(
        out,
        "cmp:1:1:1:1:1:1\n\
         strcoll:1\n\
         strxfrm:5:5:2:hi:Z\n\
         memchr:1:1:1:1\n\
         strchr:1:1:1:1\n\
         strrchr:1:1:1:1\n\
         strpbrk:1:1:1\n\
         spn:3:3\n\
         strstr:1:1:1:1\n\
         strtok:alpha|beta|gamma|1\n\
         strerror:1:1:1:1:1:1\n"
    );
    Ok(())
}

#[test]
fn cstring_signatures_and_const_overloads() -> Result<(), String> {
    let out = run(r#"#include <cstring>
#include <type_traits>
#include <cstdio>

#ifndef NULL
#error NULL not defined
#endif

int main() {
    std::size_t s = 0;
    void* vp = 0;
    const void* vpc = 0;
    char* cp = 0;
    const char* cpc = 0;

    static_assert(std::is_same<void*, decltype(std::memcpy(vp, vpc, s))>::value, "memcpy");
    static_assert(std::is_same<void*, decltype(std::memmove(vp, vpc, s))>::value, "memmove");
    static_assert(std::is_same<char*, decltype(std::strcpy(cp, cpc))>::value, "strcpy");
    static_assert(std::is_same<char*, decltype(std::strncpy(cp, cpc, s))>::value, "strncpy");
    static_assert(std::is_same<char*, decltype(std::strcat(cp, cpc))>::value, "strcat");
    static_assert(std::is_same<char*, decltype(std::strncat(cp, cpc, s))>::value, "strncat");
    static_assert(std::is_same<int, decltype(std::memcmp(vpc, vpc, s))>::value, "memcmp");
    static_assert(std::is_same<int, decltype(std::strcmp(cpc, cpc))>::value, "strcmp");
    static_assert(std::is_same<int, decltype(std::strncmp(cpc, cpc, s))>::value, "strncmp");
    static_assert(std::is_same<int, decltype(std::strcoll(cpc, cpc))>::value, "strcoll");
    static_assert(std::is_same<std::size_t, decltype(std::strxfrm(cp, cpc, s))>::value, "strxfrm");
    static_assert(std::is_same<std::size_t, decltype(std::strcspn(cpc, cpc))>::value, "strcspn");
    static_assert(std::is_same<std::size_t, decltype(std::strspn(cpc, cpc))>::value, "strspn");
    static_assert(std::is_same<char*, decltype(std::strtok(cp, cpc))>::value, "strtok");
    static_assert(std::is_same<void*, decltype(std::memset(vp, 0, s))>::value, "memset");
    static_assert(std::is_same<char*, decltype(std::strerror(0))>::value, "strerror");
    static_assert(std::is_same<std::size_t, decltype(std::strlen(cpc))>::value, "strlen");

    char storage[] = "hello world";
    const char* cs = storage;
    char* ms = storage;
    const void* cv = storage;
    void* mv = storage;

    static_assert(std::is_same<const char*, decltype(std::strchr(cs, 'l'))>::value, "strchr c");
    static_assert(std::is_same<char*, decltype(std::strchr(ms, 'l'))>::value, "strchr m");
    static_assert(std::is_same<const char*, decltype(std::strpbrk(cs, "el"))>::value, "strpbrk c");
    static_assert(std::is_same<char*, decltype(std::strpbrk(ms, "el"))>::value, "strpbrk m");
    static_assert(std::is_same<const char*, decltype(std::strrchr(cs, 'l'))>::value, "strrchr c");
    static_assert(std::is_same<char*, decltype(std::strrchr(ms, 'l'))>::value, "strrchr m");
    static_assert(std::is_same<const void*, decltype(std::memchr(cv, 'l', 11))>::value, "memchr c");
    static_assert(std::is_same<void*, decltype(std::memchr(mv, 'l', 11))>::value, "memchr m");
    static_assert(std::is_same<const char*, decltype(std::strstr(cs, "wor"))>::value, "strstr c");
    static_assert(std::is_same<char*, decltype(std::strstr(ms, "wor"))>::value, "strstr m");

    int (*cmp_fp)(const char*, const char*) = &std::strcmp;
    char* (*chr_m_fp)(char*, int) = &std::strchr;
    const char* (*chr_c_fp)(const char*, int) = &std::strchr;

    std::printf("%d %d %d %d %d %d %d %d %d %d %d %d %d\n",
                std::strchr(cs, 'l') == &storage[2],
                std::strchr(ms, 'l') == &storage[2],
                std::strpbrk(cs, "el") == &storage[1],
                std::strpbrk(ms, "el") == &storage[1],
                std::strrchr(cs, 'l') == &storage[9],
                std::strrchr(ms, 'l') == &storage[9],
                std::memchr(cv, 'l', 11) == &storage[2],
                std::memchr(mv, 'l', 11) == &storage[2],
                std::strstr(cs, "wor") == &storage[6],
                std::strstr(ms, "wor") == &storage[6],
                cmp_fp("a", "b") < 0,
                chr_m_fp(ms, 'w') == &storage[6],
                chr_c_fp(cs, 'w') == &storage[6]);
    return 0;
}"#)?;
    assert_eq!(out, "1 1 1 1 1 1 1 1 1 1 1 1 1\n");
    Ok(())
}

#[test]
fn bits_stdcpp_includes_cstring() -> Result<(), String> {
    let out = run(r#"#include <bits/stdc++.h>
#include <cstdio>
#ifndef _LIBCPP_CSTRING
#error bits/stdc++.h did not include <cstring>
#endif
int main() {
    std::printf("%zu\n", std::strlen("cppbolt"));
    return 0;
}"#)?;
    assert_eq!(out, "7\n");
    Ok(())
}

#[test]
fn const_cast_array_to_pointer_decay() -> Result<(), String> {
    let out = run(r#"#include <cstdio>
int main() {
    char* p = const_cast<char*>("abc");
    char a[4] = "xyz";
    const char (&ra)[4] = a;
    char* q = const_cast<char*>(ra);
    int grid[2][3] = {{1, 2, 3}, {4, 5, 6}};
    const int (&rgrid)[2][3] = grid;
    std::printf("%c%c%c:%c%c%c:%d\n", p[0], p[1], p[2], q[0], q[1], q[2], rgrid[1][2]);
    return 0;
}"#)?;
    assert_eq!(out, "abc:xyz:6\n");

    let err = match cppbolt::compile(
        r#"int main() {
    int* p = const_cast<int*>("abc");
    return p == 0;
}"#,
    ) {
        Ok(_) => return Err("const_cast<int*>(\"abc\") must fail to compile".to_string()),
        Err(err) => err,
    };
    assert!(
        err.message.contains("const_cast"),
        "unexpected error: {}",
        err.message
    );

    let drop_const = cppbolt::compile(
        r#"int main() {
    const char c[4] = "xyz";
    char (&rc)[4] = c;
    return rc[0];
}"#,
    );
    assert!(
        drop_const.is_err(),
        "binding non-const array reference to const array must fail"
    );

    let derived_array_ref = cppbolt::compile(
        r#"struct Base { int x; };
struct Derived : Base { int y; };
int main() {
    Derived d[2];
    Base (&rb)[2] = d;
    return rb[0].x;
}"#,
    );
    assert!(
        derived_array_ref.is_err(),
        "Derived[2] must not bind to Base(&)[2]"
    );

    let aligned_drop_const = cppbolt::compile(
        r#"int main() {
    alignas(16) const char c[4] = "xyz";
    char (&rc)[4] = c;
    return rc[0];
}"#,
    );
    assert!(
        aligned_drop_const.is_err(),
        "alignas(16) const char[4] must not bind to char(&)[4]"
    );

    let ok_top_const = run(r#"#include <cstring>
#include <cstdio>
int main() {
    char* const cp = const_cast<char* const>("abc");
    std::printf("%s:%s\n", cp, std::strerror(-2147483647 - 1));
    return 0;
}"#)?;
    assert_eq!(ok_top_const, "abc:Unknown error -2147483648\n");
    Ok(())
}

#[test]
fn memory_ops_are_addressable_and_use_bulk_memory() -> Result<(), String> {
    let out = run(r#"#include <cstring>
#include <cstdio>

int main() {
    void* (*cpy_fp)(void*, const void*, std::size_t) = &std::memcpy;
    void* (*mov_fp)(void*, const void*, std::size_t) = &std::memmove;
    void* (*set_fp)(void*, int, std::size_t) = &std::memset;

    char buf[8];
    void* sr = set_fp(buf, 'a', 8);
    void* cr = cpy_fp(buf, "hello", 6);
    void* mr = mov_fp(buf + 1, buf, 6);
    std::printf("%d:%d:%d:%s\n", sr == buf, cr == buf, mr == buf + 1, buf);
    return 0;
}"#)?;
    assert_eq!(out, "1:1:1:hhello\n");

    let wasm = cppbolt::compile(
        r#"#include <cstring>
int main() {
    char buf[8];
    std::memset(buf, 'x', 8);
    std::memcpy(buf, "hi", 3);
    std::memmove(buf + 1, buf, 3);
    return buf[2];
}"#,
    )
    .map_err(|e| format!("{}:{}: {}", e.line, e.col, e.message))?;
    assert!(
        wasm.windows(4).any(|w| w == [0xFC, 0x0A, 0x00, 0x00]),
        "expected Wasm memory.copy (0xFC 0x0A 0x00 0x00) in emitted module"
    );
    assert!(
        wasm.windows(3).any(|w| w == [0xFC, 0x0B, 0x00]),
        "expected Wasm memory.fill (0xFC 0x0B 0x00) in emitted module"
    );
    Ok(())
}
