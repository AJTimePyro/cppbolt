use crate::common::run_cpp;

fn locals_count_source(count: usize, with_throw: bool) -> String {
    let mut src = String::from(
        "static int destroyed = 0; struct S { int v; S(int x):v(x){} ~S(){ destroyed += v; } }; int main(){\n",
    );
    for i in 0..count {
        src.push_str(&format!("    S s{i}(1);\n"));
    }
    if with_throw {
        src.push_str("    try { throw 1; } catch(int) {}\n");
    }
    src.push_str(&format!(
        "    return destroyed == {} ? 0 : destroyed;\n}}\n",
        if with_throw { count } else { 0 }
    ));
    src
}

#[test]
fn cleanup_mask_boundaries_normal_and_throw() -> Result<(), String> {
    for count in [63, 64, 65, 127, 128, 129, 191, 192, 193, 256] {
        let (code, _) = run_cpp(&locals_count_source(count, false))?;
        assert_eq!(code, 0, "normal count={count}");
        let (code, _) = run_cpp(&locals_count_source(count, true))?;
        assert_eq!(code, 0, "throw count={count}");
    }
    Ok(())
}

#[test]
fn cleanup_mask_conditional_extra_word_prologue_init() -> Result<(), String> {
    // Extra cleanup mask words are allocated on first use. The prologue must
    // zero them before any branch can skip the allocating site; otherwise
    // unwind reads uninitialized frame slots on paths that never took it.
    let mut src = String::from(
        "static int destroyed = 0; struct S { int v; S(int x):v(x){} ~S(){ destroyed += v; } }; int main(){\n  int cond = 0;\n  try {\n",
    );
    for i in 0..64 {
        src.push_str(&format!("    S a{i}(1);\n"));
    }
    src.push_str("    if (cond) {\n");
    for i in 0..8 {
        src.push_str(&format!("      S b{i}(1);\n"));
    }
    src.push_str(
        "    }\n    throw 1;\n  } catch(int) { return destroyed == 64 ? 0 : destroyed; }\n}\n",
    );
    let (code, _) = run_cpp(&src)?;
    assert_eq!(code, 0, "conditional extra-word prologue init");
    Ok(())
}

#[test]
fn cleanup_mask_partial_construction_boundary() -> Result<(), String> {
    let mut src = String::from(
        "static int destroyed = 0; struct S { int v; S(int x){ if(x<0) throw 1; v=x; } ~S(){ destroyed++; } }; int main(){ try {\n",
    );
    for i in 0..130 {
        let v = if i == 128 { -1 } else { 1 };
        src.push_str(&format!("    S s{i}({v});\n"));
    }
    src.push_str("    return 2;\n  } catch(int) { return destroyed == 128 ? 0 : destroyed; }\n}\n");
    let (code, _) = run_cpp(&src)?;
    assert_eq!(code, 0);
    Ok(())
}

#[test]
fn cleanup_mask_exception_before_after_word_boundary() -> Result<(), String> {
    // throw before boundary (index 63 active, 64 not constructed)
    let mut before = String::from(
        "static int destroyed=0; struct S{int v;S(int x){if(x<0)throw 1;v=x;}~S(){destroyed++;}}; int main(){ try{\n",
    );
    for i in 0..65 {
        let v = if i == 63 { -1 } else { 1 };
        before.push_str(&format!("S s{i}({v});\n"));
    }
    before.push_str("return 2;}catch(int){return destroyed==63?0:destroyed;}}\n");
    let (code, _) = run_cpp(&before)?;
    assert_eq!(code, 0, "before boundary");

    // throw after boundary (index 64 constructed, 65 throws)
    let mut after = String::from(
        "static int destroyed=0; struct S{int v;S(int x){if(x<0)throw 1;v=x;}~S(){destroyed++;}}; int main(){ try{\n",
    );
    for i in 0..66 {
        let v = if i == 65 { -1 } else { 1 };
        after.push_str(&format!("S s{i}({v});\n"));
    }
    after.push_str("return 2;}catch(int){return destroyed==65?0:destroyed;}}\n");
    let (code, _) = run_cpp(&after)?;
    assert_eq!(code, 0, "after boundary");
    Ok(())
}

#[test]
fn cleanup_mask_conditional_inactive_entries() -> Result<(), String> {
    let src = r#"
static int destroyed = 0;
struct S { int v; S(int x):v(x){} ~S(){ destroyed += v; } };
int main(){
  bool t = true, f = false;
  if(t){ S a(1); }
  if(f){ S b(100); }
  {
    S c(1);
    if(t){ S d(1); }
    if(f){ S e(100); }
  }
  try {
    S g(1);
    if(t){ S h(1); }
    if(f){ S i(100); }
    throw 1;
  } catch(int){}
  return destroyed == 5 ? 0 : destroyed;
}
"#;
    let (code, _) = run_cpp(src)?;
    assert_eq!(code, 0);
    Ok(())
}

#[test]
fn cleanup_mask_nested_scopes_and_early_return() -> Result<(), String> {
    let src = r#"
static int destroyed = 0;
struct S { int v; S(int x):v(x){} ~S(){ destroyed += v; } };
int f(bool early){
  S a(1);
  {
    S b(1);
    for(int i=0;i<70;i++){ S t(1); if(early && i==65) return destroyed; }
    S c(1);
  }
  return destroyed;
}
int main(){
  destroyed = 0;
  int r = f(true);
  if(destroyed != r + 3) return 1;
  destroyed = 0;
  f(false);
  return destroyed == 73 ? 0 : destroyed;
}
"#;
    let (code, _) = run_cpp(src)?;
    assert_eq!(code, 0);
    Ok(())
}

#[test]
fn cleanup_mask_recursive_independent_frames() -> Result<(), String> {
    let src = r#"
static int destroyed = 0;
struct S { int v; S(int x):v(x){} ~S(){ destroyed += v; } };
int rec(int n){
  S a(1);
  S b(1);
  S c(1);
  S d(1);
  S e(1);
  if(n==0) return 1;
  return rec(n-1) + 1;
}
int main(){
  int r = rec(40);
  return (r==41 && destroyed==205) ? 0 : destroyed;
}
"#;
    let (code, _) = run_cpp(src)?;
    assert_eq!(code, 0);
    Ok(())
}

#[test]
fn cleanup_mask_repeated_calls() -> Result<(), String> {
    let src = r#"
static int destroyed = 0;
struct S { int v; S(int x):v(x){} ~S(){ destroyed += v; } };
void f(bool thr){
  S a(1);
  for(int i=0;i<70;i++){ S t(1); }
  S b(1);
  if(thr) throw 1;
}
int main(){
  for(int k=0;k<20;k++){
    destroyed = 0;
    f(false);
    if(destroyed != 72) return 1;
  }
  for(int k=0;k<20;k++){
    destroyed = 0;
    try { f(true); } catch(int){}
    if(destroyed != 72) return 2;
  }
  return 0;
}
"#;
    let (code, _) = run_cpp(src)?;
    assert_eq!(code, 0);
    Ok(())
}

#[test]
fn cleanup_mask_reverse_order_destruction() -> Result<(), String> {
    let src = r#"
static int seq = 0;
static int out[200];
struct S {
  int id;
  S(int i):id(i){}
  ~S(){ if(seq < 200) out[seq++] = id; }
};
int main(){
  {
    S s0(0); S s1(1); S s2(2); S s3(3); S s4(4);
    S s5(5); S s6(6); S s7(7); S s8(8); S s9(9);
    for(int i=10;i<70;i++){ S t(i); }
    S s70(70); S s71(71);
  }
  // loop: 10..69 destroyed each iteration in order; block end: 71,70,9..0
  if(seq != 72) return seq+1000;
  for(int i=10;i<70;i++){ if(out[i-10] != i) return 2; }
  if(out[60]!=71 || out[61]!=70) return 3;
  if(out[62]!=9 || out[71]!=0) return 4;
  return 0;
}
"#;
    let (code, _) = run_cpp(src)?;
    assert_eq!(code, 0);
    Ok(())
}

#[test]
fn cleanup_mask_overaligned_locals() -> Result<(), String> {
    let src = r#"
static int destroyed = 0;
struct alignas(32) S {
  int v;
  S(int x):v(x){}
  ~S(){ destroyed += v; }
};
int main(){
  {
    S a(1);
    for(int i=0;i<70;i++){ S t(1); }
    S b(1);
  }
  return destroyed == 72 ? 0 : destroyed;
}
"#;
    let (code, _) = run_cpp(src)?;
    assert_eq!(code, 0);
    Ok(())
}
