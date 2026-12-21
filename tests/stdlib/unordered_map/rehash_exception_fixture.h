#pragma once

// Throwing hash-table predicate shared by the rehash exception-safety tests.

#include <cstdio>
#include <detail/containers/hash_table.h>

int g_calls = 0;
int g_throw_at = -1;

struct ThrowingEq {
    bool operator()(int a, int b) const {
        ++g_calls;
        if (g_calls == g_throw_at)
            throw 7;
        return a == b;
    }
};

typedef std::pair<const int, int> Value;
typedef std::__hash_table_hasher<int, Value, std::hash<int> > Hasher;
typedef std::__hash_table_equal<int, Value, ThrowingEq> Equal;
typedef std::__hash_table_impl<std::__hash_value_type<int, int>, Hasher, Equal,
                               std::allocator<Value> >
    Table;
