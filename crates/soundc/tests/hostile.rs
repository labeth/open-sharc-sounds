// ENGMODEL-OWNER-UNIT: FU-SND-SOUNDC
//! Modules that would harm the engine or other sounds are refused, each beside its right twin,
//! which is built: more stack than there is, code from elsewhere, data of others, a pointer of the
//! engine overwritten.

#[allow(dead_code)] // (this file measures no module)
mod common;

use common::own::{accepted, built, c, module};
use soundc::{Built, Lang, Severity};
use soundpack::limits::{IMPORT_STACK_WORDS, STACK_WORDS};

/// A module with functions of its own before `init`.
fn with(functions: &str, state: &str, process: &str) -> Built {
    let own = format!("{functions}\nstatic int init(");
    let c = module(state, "", process).replace("static int init(", &own);
    built(&c, Lang::C)
}

/// The module is refused, and its last message says this.
fn refused_for(b: &Built, why: &str) {
    assert!(b.module.is_none() && b.ohx.is_none(), "{why}");
    let d = b.diagnostics.last().unwrap();
    assert!(
        d.severity == Severity::Error && d.message.contains(why),
        "{why}: {d:?}"
    );
}

/// A process that uses the last word of `words` words on the stack.
fn local(words: u32) -> String {
    format!(
        "{{ volatile float x[{words}]; x[{words}u - 1u] = in[0][0]; s->a[0] = x[{words}u - 1u]; }}"
    )
}

// TRLC-LINKS: REQ-SND-085
#[test]
fn a_large_array_on_the_stack_is_refused() {
    let at = |words| c("float a[8];", "", &local(words));
    accepted(&at(1000));
    let b = at(3000);
    refused_for(&b, "of stack");
    let d = b.diagnostics.last().unwrap();
    assert!(d.message.contains("process takes 30"), "{d:?}");
    assert_eq!(d.line, 8, "the line of process");
}

// TRLC-LINKS: REQ-SND-085
#[test]
fn all_words_of_the_stack_may_be_used_and_no_more() {
    // (the frame has some words more than the array: the message says how many)
    let at = |words, more: &str| c("float a[8];", "", &(local(words) + more));
    let used = |b: &Built| -> u32 {
        let text = &b.diagnostics.last().unwrap().message;
        let (_, rest) = text.split_once(" of ").unwrap();
        rest.split(' ').next().unwrap().parse().unwrap()
    };
    let beside = used(&at(3000, "")) - 3000;
    accepted(&at(STACK_WORDS - beside, ""));
    assert_eq!(used(&at(STACK_WORDS - beside + 1, "")), STACK_WORDS + 1);
    let engine = "s->a[1] = tanf(s->a[2]);";
    let beside = used(&at(3000, engine)) - 3000;
    assert!(beside > IMPORT_STACK_WORDS);
    accepted(&at(STACK_WORDS - beside, engine));
    assert_eq!(used(&at(STACK_WORDS - beside + 1, engine)), STACK_WORDS + 1);
}

// TRLC-LINKS: REQ-SND-085
#[test]
fn an_array_without_a_known_size_on_the_stack_is_refused() {
    let at = |words: &str| {
        let code = format!("{{ uint32_t k = (uint32_t)in[0][0] & 15u; volatile float x[{words}]; x[k] = 1.0f; s->a[0] = x[0]; }}");
        c("float a[8];", "", &code)
    };
    accepted(&at("16u"));
    refused_for(&at("k + 1u"), "variable length arrays are not supported");
}

// TRLC-LINKS: REQ-SND-085
#[test]
fn a_function_that_calls_itself_is_refused() {
    let at = |deeper: &str| {
        let f = format!("static __attribute__((noinline)) float g(uint32_t k) {{ return (float)k; }}
static __attribute__((noinline)) float f(uint32_t k) {{ volatile float x[64]; x[k & 63u] = 1.0f; return k ? {deeper}(k - 1u) + x[3] : x[0]; }}");
        with(&f, "float a[8];", "s->a[0] = f((uint32_t)in[0][0]);")
    };
    accepted(&at("g"));
    refused_for(&at("f"), "f calls itself");
}

// TRLC-LINKS: REQ-SND-074
#[test]
fn assembly_is_refused() {
    let f = |body: &str| format!("static __attribute__((noinline)) void f(st *s) {body}");
    accepted(&with(&f("{ s->a[0] = 1.0f; }"), "float a[8];", "f(s);"));
    let asm = "asm(\"dm(0x80000)=r0;\");";
    let cases = [
        with("", "float a[8];", asm),
        with(
            "asm(\".global _f; _f: dm(0x80000)=r0; rts;\"); void f(st *s);",
            "float a[8];",
            "f(s);",
        ),
        with(
            "__attribute__((naked)) static void f(st *s) { __asm__ volatile(\"nop;\"); }",
            "float a[8];",
            "f(s);",
        ),
    ];
    for b in cases {
        assert!(b.module.is_none(), "{:?}", b.diagnostics);
    }
}

// TRLC-LINKS: REQ-SND-074
#[test]
fn a_call_through_a_made_up_address_is_refused() {
    let f = "static void f(st *s) { s->a[0] = 1.0f; }";
    accepted(&with(f, "float a[8];", "f(s);"));
    let kept = module(
        "float a[8]; void (*fp)(void);",
        "s->fp = (void (*)(void))0x90000;",
        "s->fp();",
    );
    for b in [
        built(&kept, Lang::C),
        with(f, "float a[8];", "((void (*)(void))(uint32_t)in[0][0])();"),
    ] {
        assert!(b.module.is_none(), "{:?}", b.diagnostics);
    }
}

// TRLC-LINKS: REQ-SND-086
#[test]
fn what_others_read_too_is_only_read() {
    accepted(&c(
        "float a[8];",
        "",
        "s->a[0] = in[0][0] + (float)((const uint32_t *)&g_tp)[3];",
    ));
    for (code, what) in [
        ("((uint32_t *)&g_tp)[3] = 7u;", "g_tp"),
        ("((float *)in[0])[0] = 5.0f;", "input samples"),
        ("mem_zero((float *)in[0], n);", "input samples"),
        (
            "{ float *q = (float *)in[0]; for (i = 0; i < n; i++) q[i] *= 2.0f; }",
            "input samples",
        ),
    ] {
        refused_for(
            &c("float a[8];", "", code),
            &format!("writes {what}, which is only to be read"),
        );
    }
    // (what a sound gives out is its own)
    accepted(&c(
        "float a[8];",
        "",
        "out[0][3] = in[0][3]; mem_zero(out[0], n);",
    ));
}

// TRLC-LINKS: REQ-SND-074
#[test]
fn code_and_the_pointers_of_the_engine_stay_as_they_are() {
    accepted(&c("float a[8];", "", "out[0][0] = s->a[0];"));
    for code in [
        "((float **)out)[0] = (float *)0x80000; out[0][0] = 1.0f;",
        "*(uint32_t *)(void *)&process = 0u;",
    ] {
        let b = c("float a[8];", "", code);
        assert!(b.module.is_none(), "{code}: {:?}", b.diagnostics);
    }
}

// TRLC-LINKS: REQ-SND-074
#[test]
fn a_length_from_a_signal_is_refused() {
    let at = |words: &str| {
        let copy = "void *memcpy(void *, const void *, uint32_t);\ntypedef struct {";
        let m = module("float a[8];", "", &format!("memcpy(s->a, in[0], {words});"));
        built(&m.replacen("typedef struct {", copy, 1), Lang::C)
    };
    accepted(&at("(uint32_t)in[0][0] & 7u"));
    assert!(at("(uint32_t)(int32_t)in[0][0]").module.is_none());
}
