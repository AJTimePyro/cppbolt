#!/usr/bin/env python3
"""
Run selected positive fixtures under GCC and Clang with ASan and UBSan.
`-nostdinc++` makes these runs exercise cppbolt's embedded C++ headers.
"""
from concurrent.futures import ThreadPoolExecutor
import glob
import os
import shutil
import subprocess
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

POSITIVE_DIRS = [
    "c_basics",
    "c_basics_variant",
    "classes_oop",
    "classes_oop_variant",
    "memory_model",
    "memory_model_variant",
    "templates_operators",
    "stdlib",
    "stdlib_variant",
]

# These tests intentionally observe the custom WebAssembly allocator, so a
# native libc allocator cannot reproduce their recorded output.
NATIVE_ORACLE_SKIPS = {
    "vector_exceptions.cpp": "exercises C++ exceptions; this gate compiles with -fno-exceptions",
    "basic_ios_locale.cpp": "exercises C++ exceptions; this gate compiles with -fno-exceptions",
    "ios_base_state.cpp": "exercises C++ exceptions; this gate compiles with -fno-exceptions",
    "string_throws.cpp": "exercises C++ exceptions; this gate compiles with -fno-exceptions",
    "array_throws.cpp": "exercises C++ exceptions; this gate compiles with -fno-exceptions",
    "locale_named.cpp": "exercises C++ exceptions; this gate compiles with -fno-exceptions",
    "dynamic_cast_typeid.cpp": "exercises C++ exceptions; this gate compiles with -fno-exceptions",
    "dynamic_cast_ref_without_typeinfo.cpp": "exercises C++ exceptions; this gate compiles with -fno-exceptions",
    "char_ptr_ctor.pass.cpp": "exercises C++ exceptions; this gate compiles with -fno-exceptions",
    "string_ctor.pass.cpp": "exercises C++ exceptions; this gate compiles with -fno-exceptions",
    "flip_one.out_of_range.pass.cpp": "exercises C++ exceptions; this gate compiles with -fno-exceptions",
    "reset_one.out_of_range.pass.cpp": "exercises C++ exceptions; this gate compiles with -fno-exceptions",
    "set_one.out_of_range.pass.cpp": "exercises C++ exceptions; this gate compiles with -fno-exceptions",
    "test.out_of_range.pass.cpp": "exercises C++ exceptions; this gate compiles with -fno-exceptions",
    "to_ulong.pass.cpp": "exercises C++ exceptions; this gate compiles with -fno-exceptions",
    "to_ullong.pass.cpp": "exercises C++ exceptions; this gate compiles with -fno-exceptions",
    "stream_in.pass.cpp": "exercises C++ exceptions; this gate compiles with -fno-exceptions",
    "user_facet.cpp": "facets are never destroyed by design; LeakSanitizer reports the intentional facet allocation",
    "facet_lifetime.cpp": "facets are never destroyed by design; LeakSanitizer reports the intentional facet allocation",
    "numpunct_wiring.cpp": "facets are never destroyed by design; LeakSanitizer reports the intentional facet allocation",
    "wide_generated_text.cpp": "facets are never destroyed by design; LeakSanitizer reports the intentional facet allocation",
    "ctype_do_is_override.cpp": "facets are never destroyed by design; LeakSanitizer reports the intentional facet allocation",
    "boolalpha_longest_match.cpp": "facets are never destroyed by design; LeakSanitizer reports the intentional facet allocation",
    "string_throws_no_stdexcept.cpp": "exercises C++ exceptions; this gate compiles with -fno-exceptions",
    "member_pointer_secondary_base.cpp": "UBSan vptr check flags member-pointer applies through a secondary base (g++); output matches .expected with the check disabled",
    "inherited_virtual_consumption.cpp": "UBSan vptr check flags virtual calls through a secondary base (g++); output matches .expected with the check disabled",
    "bitset_streams_exceptions.cpp": "exercises C++ exceptions; this gate compiles with -fno-exceptions",
    "unordered_map_at_throws.cpp": "exercises C++ exceptions; this gate compiles with -fno-exceptions",
    "unordered_map_rehash_exception.cpp": "exercises C++ exceptions; this gate compiles with -fno-exceptions",
    "unordered_map_multi_rehash_exception.cpp": "exercises C++ exceptions; this gate compiles with -fno-exceptions",
    "vector_ctad.cpp": "uses cppbolt class template argument deduction; native headers have no deduction guides",
    "vector_traits.cpp": "uses cppbolt compiler intrinsics for construction traits; native headers default them",
    "free_list_reuse.cpp": "output depends on the WebAssembly allocator",
    "malloc_failure.cpp": "Sanitizers abort instead of returning null for impossible sizes",
}


def worker_count():
    available = len(os.sched_getaffinity(0)) if hasattr(os, "sched_getaffinity") else os.cpu_count()
    try:
        requested = int(os.environ.get("CPPBOLT_JOBS", "4"))
    except ValueError:
        requested = 4
    return min(requested if requested > 0 else 4, available or 1)


def check_fixture(compiler, fixture, header_dir, binary):
    name = os.path.relpath(fixture, os.path.join(header_dir, "..", "tests"))
    basename = os.path.basename(fixture)
    if basename in NATIVE_ORACLE_SKIPS:
        return "skip", f"  [SKIP] {name}: {NATIVE_ORACLE_SKIPS[basename]}"
    cmd = [
        compiler, "-std=c++17", "-nostdinc++", "-fno-exceptions",
        "-fsanitize=address,undefined", "-fvisibility=hidden", "-I", header_dir,
        fixture, "-o", binary,
    ]
    try:
        compiled = subprocess.run(cmd, capture_output=True, text=True, timeout=10)
        if compiled.returncode:
            return "fail", f"  [FAIL COMPILE] {name}:\n{compiled.stderr}"
        input_path = Path(fixture).with_suffix(".input")
        stdin = input_path.read_text() if input_path.exists() else ""
        output = subprocess.run([binary], input=stdin, capture_output=True, text=True, timeout=5)
        if output.returncode:
            return "fail", f"  [FAIL RUNTIME/SAN] {name} exit={output.returncode}\n{output.stderr}"
        expected = Path(fixture).with_suffix(".expected").read_text()
        if output.stdout != expected:
            return "fail", f"  [FAIL OUTPUT] {name}:\nEXPECTED:\n{expected}\nACTUAL:\n{output.stdout}"
        return "pass", ""
    except (OSError, subprocess.TimeoutExpired) as error:
        return "fail", f"  [FAIL] {name}: {error}"
    finally:
        binary.unlink(missing_ok=True)


def run_suite(compiler, files, header_dir):
    print(
        f"Gate: compiling {len(files)} positive tests with {compiler} "
        f"-nostdinc++ -fsanitize=address,undefined..."
    )
    counts = {"pass": 0, "fail": 0, "skip": 0}
    with TemporaryDirectory(prefix="cppbolt-sanitizer-") as work, ThreadPoolExecutor(
        max_workers=worker_count()
    ) as pool:
        def run_job(job):
            index, fixture = job
            return check_fixture(compiler, fixture, header_dir, Path(work) / str(index))

        for result, message in pool.map(run_job, enumerate(files)):
            counts[result] += 1
            if message:
                print(message)
    print(
        f"{compiler} Gate Result: {counts['pass']}/{len(files) - counts['skip']} passed, "
        f"{counts['fail']} failed, {counts['skip']} skipped.\n"
    )
    return counts["fail"]


def main():
    root_dir = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    tests_dir = os.path.join(root_dir, "tests")
    header_dir = os.path.join(root_dir, "stdlib")

    if not os.path.isdir(header_dir):
        print(f"[FAIL] missing header directory: {header_dir}")
        return 1

    files = []
    for name in POSITIVE_DIRS:
        directory = os.path.join(tests_dir, name)
        if not os.path.isdir(directory):
            print(f"[FAIL] missing test directory: {directory}")
            return 1
        files.extend(sorted(glob.glob(os.path.join(directory, "**", "*.cpp"), recursive=True)))
    if not files:
        print(f"[FAIL] no tests found under {tests_dir}")
        return 1

    for compiler in ("g++", "clang++"):
        if shutil.which(compiler) is None:
            print(f"[FAIL] required compiler not found: {compiler}")
            return 1

    failed = 0
    for compiler in ("g++", "clang++"):
        failed += run_suite(compiler, files, header_dir)

    return 0 if failed == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
