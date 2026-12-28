// ENGMODEL-OWNER-UNIT: FU-SND-SOUNDC
//! Modules that may use memory outside their own are refused, modules that may leave an array inside
//! it are built with a warning; the same modules one word short of that are built without a word.

#[allow(dead_code)] // (this file measures no module)
mod common;

use common::own::{accepted, asked, built, c, module, refused, LINE};
use common::{request, run};
use soundc::{Built, Lang, Request, Severity};

const HEAD: &str =
    "declare author \"a\"; declare license \"MIT\"; declare helix_class \"utility\";\n";

/// The message about a C module that is built although an access may leave an array of its state:
/// a warning about the line of `process`' text.
fn warned(b: &Built) -> String {
    assert!(b.module.is_some(), "{:?}", b.diagnostics);
    assert!(b.unproven.outside.is_empty() && !b.unproven.array.is_empty());
    let d = b.diagnostics.last().unwrap();
    assert_eq!((d.severity, d.line), (Severity::Warning, LINE), "{d:?}");
    d.message.clone()
}

// TRLC-LINKS: REQ-SND-080, REQ-SND-074, REQ-SND-072
#[test]
fn an_array_of_the_state_may_be_used_up_to_its_last_word() {
    let at = |last: u32| {
        let code = format!("s->a[s->at] = in[0][0]; s->at = s->at < {last}u ? s->at + 1u : 0u;");
        c("uint32_t at; float a[20], b[20];", "", &code)
    };
    accepted(&at(19));
    assert!(warned(&at(20)).contains("may leave its array"));
    let past_all = at(40);
    refused(&past_all);
    assert!(past_all.unproven.array.is_empty());
}

// TRLC-LINKS: REQ-SND-080, REQ-SND-074
#[test]
fn a_pointer_behind_an_array_is_not_trusted_after_a_store_past_it() {
    let at = |last: u32| {
        let code = format!(
            "s->a[s->at] = in[0][0]; s->at = s->at < {last}u ? s->at + 1u : 0u; if (s->m) s->m[7] = 0.0f;"
        );
        c("uint32_t at; float a[20]; float *m;", MEMORY, &code)
    };
    accepted(&at(19));
    refused(&at(20));
}

// TRLC-LINKS: REQ-SND-074, REQ-SND-072
#[test]
fn a_delay_line_may_be_used_up_to_its_last_word() {
    let at = |words: u32, test: &str| {
        let init = format!("s->d = mem_alloc({words}u * sizeof(float), MEM_EXT);");
        let code = format!("{test} s->d[s->at & 1023u] = in[0][0]; s->at++;");
        c("float *d; uint32_t at;", &init, &code)
    };
    accepted(&at(1024, "if (s->d)"));
    refused(&at(1023, "if (s->d)"));
    // memory that was not given
    assert!(refused(&at(1024, "")).contains("may be null"));
}

// TRLC-LINKS: REQ-SND-074
#[test]
fn a_table_may_be_read_up_to_its_last_word() {
    let at = |last: u32| {
        let code = format!(
            "{{ static const float t[5] = {{1, 2, 3, 4, 5}}; s->y = t[(uint32_t)(in[0][0] * 9.0f) % {last}u]; }}"
        );
        c("float y;", "", &code)
    };
    accepted(&at(5));
    refused(&at(6));
}

// TRLC-LINKS: REQ-SND-074
#[test]
fn a_voice_may_be_the_last_one() {
    let at = |voices: u32| {
        let code = format!("for (i = 0; i < {voices}u; i++) s->v[i].gate = s->v[i].line[i];");
        c("struct { float gate, line[8]; } v[8];", "", &code)
    };
    accepted(&at(8));
    refused(&at(9));
}

// TRLC-LINKS: REQ-SND-074, REQ-SND-072
#[test]
fn an_array_argument_must_be_as_large_as_the_engine_reads() {
    let meters = |n: u32| {
        c(
            "float y;",
            "",
            &format!("{{ float v[3] = {{s->y, 0, 0}}; mod_meters(v, {n}u); }}"),
        )
    };
    accepted(&meters(3));
    assert!(refused(&meters(4)).contains("calls mod_meters"));
    let clear = |n: u32| {
        c(
            "float a[20]; float *p;",
            "",
            &format!("mem_zero(s->a, {n}u);"),
        )
    };
    accepted(&clear(20));
    assert!(warned(&clear(21)).contains("may leave its array"));
    // (22 is the whole state)
    refused(&clear(23));
}

// TRLC-LINKS: REQ-SND-074
#[test]
fn a_function_of_the_engine_gets_what_it_asks_for() {
    // the kernel counts down from taps - 1 and from n, so 0 would run through all memory
    let fir = |taps: u32, n: u32| {
        let code = format!(
            "{{ fir_f f; f.h = s->h; f.hist = s->x; f.taps = {taps}u; f.n = {n}u; fir_f_run(&f, in[0], out[0]); }}"
        );
        c("float h[34], x[65], more[8];", "", &code)
    };
    accepted(&fir(32, 32));
    warned(&fir(33, 32));
    for (taps, n) in [(0, 32), (1, 32), (32, 0), (32, 31)] {
        refused(&fir(taps, n));
    }
    // the engine follows the addresses in a transfer block
    let acc = |more: &str| {
        let code =
            format!("acc_ch_set(&s->c, s->a, 40u, s->a, 40u, 39u, s->y); {more} acc_add(&s->c);");
        c("acc_ch c; float a[40], y[32];", "", &code)
    };
    accepted(&acc(""));
    refused(&acc("s->c.tcb[4] = 77u;"));
}

// TRLC-LINKS: REQ-SND-074
#[test]
fn the_values_of_parameters_and_events_are_not_trusted() {
    let with =
        |method: &str| module("float a[4];", "", "").replace("(void)p, (void)i, (void)v;", method);
    // (its number is: the engine asks for no parameter that the module does not have)
    let limited = "st *s = p; s->a[i + 2u] = v;";
    accepted(&built(&with(limited), Lang::C));
    let b = built(&with("st *s = p; s->a[i + 3u] = v;"), Lang::C);
    assert!(b.module.is_none(), "{:?}", b.diagnostics);
    // the number of an entry of a list is also a float that anyone can send
    let entry = "st *s = p; if (i == 0u) s->a[(uint32_t)v] = 1.0f;";
    let b = built(&with(entry), Lang::C);
    assert!(b.module.is_none(), "{:?}", b.diagnostics);
}

// TRLC-LINKS: REQ-SND-074
#[test]
fn an_address_out_of_nothing_is_refused() {
    refused(&c("float y;", "", "*(volatile uint32_t *)0x2000 = 1u;"));
}

/// A Faust sound whose own C function reads `words` words from a control on.
fn foreign(words: &str) -> String {
    format!(
        "{HEAD}import(\"stdfaust.lib\");
position = hslider(\"Position\", 0, 0, 9, 1);
process = _ * hslider(\"Level\", 1, 0, 1, 0.1) + rdtable(8, 1.0, int({words}));\n"
    )
}

// TRLC-LINKS: REQ-SND-074
#[test]
fn faust_keeps_the_index_of_a_table_inside_it() {
    accepted(&built(&foreign("position"), Lang::Faust));
}

// TRLC-LINKS: REQ-SND-074
#[test]
fn the_test_sounds_are_proven() {
    for file in [
        "kit.dsp",
        "many.dsp",
        "memories.dsp",
        "mono.dsp",
        "organ.dsp",
        "overdrive.dsp",
        "reverb.dsp",
        "voices.dsp",
        "web_both.dsp",
        "web_effect.dsp",
        "web_groups.dsp",
        "web_mono.dsp",
        "web_names.dsp",
        "web_numbers.dsp",
        "web_options.dsp",
        "web_rate.dsp",
        "web_wheel.dsp",
        "gain.c",
    ] {
        let mut r = request(file);
        r.measure = false;
        accepted(&run(&r));
    }
}

// TRLC-LINKS: REQ-SND-074
#[test]
fn an_experimental_module_is_built_with_a_warning() {
    let source = module("float a[4]; uint32_t at;", "", "s->a[s->at++] = 1.0f;");
    let mut r = asked(&source, Lang::C);
    r.experimental = true;
    let b = run(&r);
    assert!(b.module.as_ref().is_some_and(|m| m.experimental));
    let warned = |d: &soundc::Diagnostic| d.severity == Severity::Warning && d.line == LINE;
    assert!(b.diagnostics.iter().any(warned), "{:?}", b.diagnostics);
}

// TRLC-LINKS: REQ-SND-074
#[test]
fn a_check_that_gives_up_refuses_the_module_and_names_no_fault() {
    let source = module(
        "float a[4]; uint32_t at;",
        "",
        "s->a[s->at] = 1.0f; s->at = (s->at + 1u) & 3u;",
    );
    let mut r = asked(&source, Lang::C);
    assert!(run(&r).module.is_some());
    r.check_steps = 100;
    let gave_up = |b: &Built, severity| {
        let d = b.diagnostics.iter().find(|d| d.message.contains("gave up"));
        assert!(b.unproven.unfinished && b.unproven.outside.is_empty());
        assert_eq!(d.map(|d| (d.severity, d.line)), Some((severity, 0)));
        assert!(d.unwrap().message.contains("no fault was found"));
    };
    let b = run(&r);
    gave_up(&b, Severity::Error);
    assert!(b.module.is_none());
    r.experimental = true;
    let b = run(&r);
    gave_up(&b, Severity::Warning);
    assert!(b.module.is_some_and(|m| m.experimental));
}

/// Arrays with others on both sides, alone, in a structure and in every one of some structures, and
/// memory of its own (`m`, 8 words).
const STATE: &str = "float before[40]; float a[8]; float after[40];
struct { float p[4]; struct { float q[8]; float r[8]; } in; } n;
struct { float g, line[8], h[8]; } v[4]; float more[40]; uint32_t at; float *m;";
const MEMORY: &str = "s->m = mem_alloc(8u * sizeof(float), MEM_EXT);";

/// One use of an array of 8 words that is right with the numbers `good` in place of `#` and wrong
/// with each of `bad`.
struct Twins {
    what: &'static str,
    /// Statements of `process`.
    code: &'static str,
    good: &'static str,
    bad: &'static [&'static str],
}

const fn twins(
    what: &'static str,
    code: &'static str,
    (good, bad): (&'static str, &'static [&'static str]),
) -> Twins {
    Twins {
        what,
        code,
        good,
        bad,
    }
}

/// `code` in `process`; or, after `@param` or `@event`, in that method.
fn placed(code: &str) -> Built {
    let empty = "(void)p, (void)i, (void)v;";
    let source = if let Some(code) = code.strip_prefix("@param") {
        module(STATE, MEMORY, "").replace(empty, &format!("st *s = p; {code}"))
    } else if let Some(code) = code.strip_prefix("@event") {
        let event = format!(
            "static void event(void *p, uint32_t k, const uint32_t *a, uint32_t n) {{ st *s = p; {code} }}\nconst blk_class module_class = {{ .event = event,"
        );
        module(STATE, MEMORY, "").replace("const blk_class module_class = {", &event)
    } else {
        module(STATE, MEMORY, code)
    };
    let events = "declare license \"MIT\";\n * declare events \"note_on\";";
    let source = source.replace("declare license \"MIT\";", events);
    // (the import table has these, and no header does)
    let more = "#include <math.h>
void *memset(void *, int, uint32_t); void *memcpy(void *, const void *, uint32_t);
void *memmove(void *, const void *, uint32_t); int memcmp(const void *, const void *, uint32_t);
typedef struct {";
    let source = source.replacen("typedef struct {", more, 1);
    built(&source, Lang::C)
}

/// The places of the check that are the module's own code.
const USES: &[Twins] = &[
    twins("an array", "s->a[#] = 1.0f;", ("7", &["8", "-1"])),
    twins("in a structure", "s->n.in.q[#] = 1.0f;", ("7", &["8", "-1"])),
    twins("in some structures", "s->v[s->at & 3u].line[#] = 1.0f;", ("7", &["8", "-1"])),
    twins("a loop up", "for (i = 0; i < #; i++) s->a[i] = 1.0f;", ("8", &["9"])),
    twins(
        "a loop down",
        "{ int32_t k; for (k = 7; k >= #; k--) s->a[k] = 1.0f; }",
        ("0", &["-1"]),
    ),
    twins(
        "a loop in some structures",
        "for (i = 0; i < 4u; i++) { uint32_t k; for (k = 0; k < #; k++) s->v[i].line[k] = 0.0f; }",
        ("8", &["9"]),
    ),
    twins("a moving pointer", "{ float *q = s->a; while (q < s->a + #) *q++ = 1.0f; }", ("8", &["9"])),
    twins(
        "an index of the state",
        "s->a[s->at] = 1.0f; s->at = s->at + 1u < # ? s->at + 1u : 0u;",
        ("8u", &["9u"]),
    ),
    twins(
        "an index of the state that goes down",
        "s->a[(int32_t)s->at - #] = 1.0f; s->at = s->at > 0u ? s->at - 1u : 7u;",
        ("0", &["1", "-1"]),
    ),
    twins("a remainder", "s->a[s->at++ % #] = 1.0f;", ("8u", &["9u"])),
    twins("a parameter's number", "@param s->a[(int32_t)i + #] = v;", ("6", &["7", "-1"])),
    twins(
        "a parameter's value",
        "@param { int32_t k = (int32_t)v; if (k >= 0 && k < #) s->a[k] = 1.0f; (void)i; }",
        ("8", &["9"]),
    ),
    twins(
        "a negative value of a parameter",
        "@param { int32_t k = (int32_t)v; if (k >= # && k < 8) s->a[k] = 1.0f; (void)i; }",
        ("0", &["-1"]),
    ),
    twins(
        "a note",
        "@event if (k == EV_NOTE_ON && n >= 2u && a[0] >= 60u && a[0] < #) s->a[a[0] - 60u] = 1.0f;",
        ("68u", &["69u"]),
    ),
    twins(
        "a note too low",
        "@event if (k == EV_NOTE_ON && n >= 2u && a[0] >= # && a[0] < 68u) s->a[(int32_t)a[0] - 60] = 1.0f;",
        ("60u", &["59u"]),
    ),
    twins(
        "an argument of an event",
        "@event if (k == EV_NOTE_ON && n == 2u) s->a[0] = (float)a[#];",
        ("1", &["2", "-1"]),
    ),
];

/// The functions of the import table that take a pointer; `#` words of the array are too many, or
/// the array begins too early.
const CALLS: &[Twins] = &[
    twins("mem_zero", "mem_zero(s->a, #);", ("8u", &["9u"])),
    twins(
        "mem_zero before",
        "mem_zero(s->a + #, 8u);",
        ("0", &["1", "-1"]),
    ),
    twins("memset", "memset(s->a, 0, #);", ("8u", &["9u"])),
    twins("memcpy to", "memcpy(s->a, s->after, #);", ("8u", &["9u"])),
    twins("memcpy from", "memcpy(s->after, s->a, #);", ("8u", &["9u"])),
    twins(
        "memcpy from before",
        "memcpy(s->after, s->a + #, 7u);",
        ("0", &["-1"]),
    ),
    twins("memmove to", "memmove(s->a, s->after, #);", ("8u", &["9u"])),
    twins(
        "memmove from",
        "memmove(s->after, s->a, #);",
        ("8u", &["9u"]),
    ),
    twins(
        "memcmp",
        "s->at = memcmp(s->a, s->after, #) != 0;",
        ("8u", &["9u"]),
    ),
    twins(
        "memcmp of the second",
        "s->at = memcmp(s->after, s->a, #) != 0;",
        ("8u", &["9u"]),
    ),
    twins(
        "modff",
        "s->at = modff(in[0][0], s->a + #) > 0.0f;",
        ("7", &["8", "-1"]),
    ),
    twins(
        "mod_meters",
        "mod_meters(s->a + #, 4u);",
        ("4", &["5", "-1"]),
    ),
    twins(
        "mod_emit_event",
        "mod_emit_event(EV_NOTE_ON, (const uint32_t *)s->a + #, 2u);",
        ("6", &["7", "-1"]),
    ),
    twins(
        "acc_ch_set: coefficients",
        "{ acc_ch c; acc_ch_set(&c, s->a, #, s->before, 40u, 0u, s->after); acc_add(&c); }",
        ("8u", &["9u"]),
    ),
    twins(
        "acc_ch_set: input",
        "{ acc_ch c; acc_ch_set(&c, s->before, 4u, s->a, #, 0u, s->after); acc_add(&c); }",
        ("8u", &["9u"]),
    ),
    twins(
        "acc_ch_set: output",
        "{ acc_ch c; acc_ch_set(&c, s->a, 4u, s->a, 8u, 0u, s->after + #); acc_add(&c); }",
        ("8", &["9", "-1"]),
    ),
    twins(
        "fir_f_run: input",
        "{ fir_f f = { s->a, s->more, 6u, 32u }; fir_f_run(&f, s->after + #, out[0]); }",
        ("8", &["9", "-1"]),
    ),
    twins(
        "fir_f_run: output",
        "{ fir_f f = { s->a, s->more, 6u, 32u }; fir_f_run(&f, in[0], s->after + #); }",
        ("8", &["9", "-1"]),
    ),
    twins(
        "fir_f_run: taps",
        "{ fir_f f = { s->a, s->more, #, 32u }; fir_f_run(&f, in[0], out[0]); }",
        ("6u", &["7u"]),
    ),
];

/// Builds the right one and each wrong one.
fn both_ways(t: &Twins, code: &str) {
    let good = placed(&code.replace('#', t.good));
    let said: Vec<_> = good.diagnostics.iter().map(|d| &d.message).collect();
    assert!(
        good.module.is_some() && said.is_empty(),
        "{}: {said:?}",
        t.what
    );
    for bad in t.bad {
        let b = placed(&code.replace('#', bad));
        let open = b.unproven.outside.len() + b.unproven.array.len();
        assert!(open > 0, "{} with {bad}: {:?}", t.what, b.diagnostics);
    }
}

// TRLC-LINKS: REQ-SND-074, REQ-SND-080
#[test]
fn one_word_too_far_and_one_too_early_are_found() {
    USES.iter().for_each(|t| both_ways(t, t.code));
}

// TRLC-LINKS: REQ-SND-074
#[test]
fn they_are_found_in_memory_of_its_own() {
    for t in USES.iter().filter(|t| t.code.contains("s->a[")) {
        let (place, code) = match t.code.split_once(' ') {
            Some((p, rest)) if p.starts_with('@') => (p, rest),
            _ => ("", t.code),
        };
        let code = format!("{place} if (s->m) {{ {} }}", code.replace("s->a[", "s->m["));
        both_ways(t, &code);
        // (nothing of the module follows that memory, so this one is refused)
        let wrong = placed(&code.replace('#', t.bad[0]));
        assert!(wrong.module.is_none(), "{}", t.what);
    }
}

// TRLC-LINKS: REQ-SND-074, REQ-SND-080
#[test]
fn an_array_is_found_too_small_for_a_function_of_the_engine() {
    CALLS.iter().for_each(|t| both_ways(t, t.code));
}

// TRLC-LINKS: REQ-SND-074, REQ-SND-080
#[test]
fn one_word_too_many_is_found_behind_a_function_of_the_module() {
    let own = |words: &str| {
        let helper = "static void __attribute__((noinline)) fill(float *q, uint32_t k) { while (k--) *q++ = 1.0f; }\nstatic int init(";
        let m = module(
            STATE,
            MEMORY,
            &format!("fill(s->a, {words}); fill(s->before, 40u);"),
        );
        built(&m.replace("static int init(", helper), Lang::C)
    };
    let good = own("8u");
    assert!(
        good.module.is_some() && good.diagnostics.is_empty(),
        "{:?}",
        good.diagnostics
    );
    assert!(!own("9u").unproven.array.is_empty());
}

// TRLC-LINKS: REQ-SND-074
#[test]
fn an_item_of_the_library_has_the_words_the_engine_says() {
    let last = |index: &str| {
        format!("{{ uint32_t w; const float *h = mod_resource(1u, RES_IR, &w); if (h && w > 0u) s->a[0] = h[{index}]; }}")
    };
    let good = placed(&last("w - 1u"));
    assert!(
        good.module.is_some() && good.diagnostics.is_empty(),
        "{:?}",
        good.diagnostics
    );
    for bad in ["w", "-1", "0u + s->at"] {
        assert!(placed(&last(bad)).module.is_none(), "{bad}");
    }
}

// TRLC-LINKS: REQ-SND-072
#[test]
fn a_place_in_an_included_file_is_named_with_that_file() {
    let own = module("float a[4]; uint32_t at;", "s->at = 4u;", "/**/");
    let source = own
        .replace(
            "#include \"block.h\"",
            "#include \"block.h\"\n#include \"t.h\"",
        )
        .replace("/**/", "wrong(s->a, s->at);")
        + "//@file t.h\n\nstatic void wrong(float *a, uint32_t k)\n{\n    a[k] = 1.0f;\n}\n";
    let b = built(&source, Lang::C);
    assert!(b.module.is_none());
    let d = b.diagnostics.last().unwrap();
    assert_eq!((d.file.as_str(), d.line), ("t.h", 4), "{d:?}");
}

/// A sound for the whole unit in which each DSP uses its state at a place of its own.
fn whole_unit(first: &str, second: &str) -> Built {
    let c = include_str!("sounds/pair.c")
        .replace("s->state[i]", &format!("s->state[{second}]"))
        .replace(
            "out[0][i] = in[0][i];",
            &format!("out[0][i] = s->state[{first}] = in[0][i];"),
        );
    let mut r = Request::new(&c, Lang::C, "t");
    r.measure = false;
    r.ui = Some(include_str!("sounds/pair.ui.json").into());
    run(&r)
}

// TRLC-LINKS: REQ-SND-074
#[test]
fn both_parts_of_a_sound_for_the_whole_unit_are_checked() {
    let cases = [
        ("0u", "i + 5968u", true),
        ("1u", "i + 5968u", false),
        ("0u", "i + 5969u", false),
    ];
    for (first, second, right) in cases {
        let b = whole_unit(first, second);
        let text = &b.diagnostics;
        assert_eq!(b.module.is_some(), right, "{first} {second}: {text:?}");
        assert_eq!(b.unproven.outside.is_empty(), right, "{first} {second}");
    }
}

/// The memories that Faust gives these programs, by reading its own C: the two of a phasor, and with a
/// filter or a delay those of its past samples. The two of 8192 words lie outside the state.
const MEMORIES: [(&str, &[&str]); 5] = [
    ("kit.dsp", &[]),
    ("voices.dsp", &[]),
    ("organ.dsp", &["fRec0[2]", "iVec0[2]"]),
    (
        "reverb.dsp",
        &["fRec0[8192]", "fRec1[2]", "fRec2[8192]", "fRec3[2]"],
    ),
    (
        "overdrive.dsp",
        &[
            "fRec0[3]",
            "fRec1[2]",
            "fRec2[2]",
            "fRec3[2]",
            "fVec0[2]",
            "fVec2[2]",
            "fVec3[1024]",
            "iVec1[2]",
        ],
    ),
];

/// The memories of the program in `c`, as `NAME[WORDS]`, in the order of the letters: the arrays of its
/// structure, and those behind a pointer there with the words that are asked for.
fn memories(c: &str) -> Vec<String> {
    let state = c.split_once("typedef struct {").unwrap().1;
    let state = state.split_once("} md;").unwrap().0;
    let inside = state.lines().filter(|l| l.contains('['));
    let inside = inside.map(|l| l.trim().trim_end_matches(';').split_once(' ').unwrap().1);
    let asked = c.split("mem_alloc_hot(").skip(1).filter_map(|call| {
        let (words, rest) = call.split_once("u * sizeof(uint32_t), (float **)&s->v[k].")?;
        Some(format!("{}[{words}]", rest.split_once(')')?.0))
    });
    let mut all: Vec<String> = inside.map(String::from).chain(asked).collect();
    all.sort();
    all
}

/// The program with one word less in `memory`, also where that is asked for and cleared.
fn one_word_less(c: &str, memory: &str) -> String {
    let (name, words) = memory.trim_end_matches(']').split_once('[').unwrap();
    let less = words.parse::<u32>().unwrap() - 1;
    let places = [
        ("", format!(" {name}["), "];"),
        (
            "mem_alloc_hot(",
            String::new(),
            &*format!("u * sizeof(uint32_t), (float **)&s->v[k].{name})"),
        ),
        ("hx_clear(s, ", format!("s->v[k].{name}, "), "u)"),
    ];
    places
        .iter()
        .fold(c.to_string(), |c, (before, own, after)| {
            let text = |n: &str| format!("{before}{own}{n}{after}");
            c.replace(&text(words), &text(&less.to_string()))
        })
}

/// Faust makes its delay lines and memories as long as its loops use them, so each is one word too
/// short when it loses one. The loops are Faust's own, not written for this test.
// TRLC-LINKS: REQ-SND-074
#[test]
fn a_loop_of_faust_is_found_in_a_memory_one_word_too_short() {
    for (file, expected) in MEMORIES {
        let mut r = request(file);
        r.measure = false;
        let b = run(&r);
        assert_eq!(memories(&b.c), expected, "{file}");
        let open = |c: &str| {
            let found = soundc::bounds::unproven((c, "t"), r.check_steps).unwrap();
            assert!(!found.unfinished, "{file}");
            found.outside.len() + found.array.len()
        };
        assert_eq!(open(&b.c), 0, "{file} as it is");
        for memory in expected {
            let shorter = one_word_less(&b.c, memory);
            assert_ne!(shorter, b.c, "{file}: {memory}");
            assert!(
                open(&shorter) > 0,
                "{file}: {memory} is called proven one word short"
            );
        }
    }
}
