// ENGMODEL-OWNER-UNIT: FU-SND-SOUNDC
//! What soundc makes of a source, and what it refuses.

mod common;

use common::{module, request, run, sounds};
use soundc::sim::{render, Action, Take};
use soundc::{Lang, Request, Severity};
use soundpack::limits;
use soundpack::module::{Module, Size, PF_SMOOTH};
use std::process::Command;
use std::sync::Mutex;

const HEAD: &str = "import(\"stdfaust.lib\");\ndeclare author \"a\"; declare license \"MIT\"; declare helix_class \"utility\";\n";

/// The first error of a build that must fail.
fn refusal(r: &Request) -> String {
    let b = run(r);
    assert!(b.module.is_none() && b.ohx.is_none());
    b.diagnostics.last().unwrap().message.clone()
}

fn faust(text: &str) -> Request {
    Request::new(format!("{HEAD}{text}"), Lang::Faust, "t")
}

/// Runs the C that Faust writes for `file` on this computer over the test signal.
fn on_this_computer(file: &str, input: &[f32]) -> Vec<f32> {
    use soundc::faust::{Faust, Job, Program};
    let r = request(file);
    let source = soundc::source::Source::parse(&r.source).unwrap();
    let job = Job {
        name: &r.name,
        source: &source,
        program: Program::Process,
    };
    let c = soundc::native::Process::find()
        .unwrap()
        .compile(&job)
        .unwrap()
        .c;
    let dir = std::env::temp_dir().join(format!("soundc-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let main = "
#include <stdio.h>
int main(void) {
    static float x[32], y[32]; float *in[1] = {x}, *out[1] = {y};
    md *d = newmd(); initmd(d, 48000);
    while (fread(x, 4, 32, stdin) == 32) { controlmd(d); computemd(d, 32, in, out); fwrite(y, 4, 32, stdout); }
    return 0;
}";
    let defines = "typedef struct UIGlue UIGlue; typedef struct MetaGlue MetaGlue;\n#include <math.h>\n#define FAUSTFLOAT float\n#define max(a,b) ((a)>(b)?(a):(b))\n#define min(a,b) ((a)<(b)?(a):(b))\n";
    // (the descriptions of the UI and the metadata need Faust's glue headers: cut)
    let cut = |c: String, head: &str| match c.find(head) {
        Some(a) => {
            let z = a + c[a..].find("\n}\n").unwrap() + 3;
            format!("{}{}", &c[..a], &c[z..])
        }
        None => c,
    };
    let c = cut(cut(c, "void metadatamd("), "void buildUserInterfacemd(");
    std::fs::write(dir.join("r.c"), format!("{defines}{c}{main}")).unwrap();
    let raw: Vec<u8> = input.iter().flat_map(|x| x.to_le_bytes()).collect();
    std::fs::write(dir.join("in"), raw).unwrap();
    let cc = Command::new("cc")
        .args(["-O1", "-o", "r", "r.c", "-lm"])
        .current_dir(&dir)
        .status();
    assert!(cc.unwrap().success());
    let out = Command::new(dir.join("r"))
        .stdin(std::fs::File::open(dir.join("in")).unwrap())
        .output()
        .unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    let words = out.stdout.chunks_exact(4);
    words
        .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .collect()
}

// TRLC-LINKS: REQ-SND-610
#[test]
fn a_module_sounds_like_the_faust_program_on_a_computer() {
    let input = soundc::measure::test_signal(600).concat();
    let want = on_this_computer("overdrive.dsp", &input);
    let take = Take {
        input: vec![input],
        blocks: 600,
        ..Take::default()
    };
    let got = render(&module(&request("overdrive.dsp")), &take).unwrap();
    assert_eq!(got[0].len(), want.len());
    let peak = want.iter().fold(0.0f32, |a, x| a.max(x.abs()));
    let pairs = got[0].iter().zip(&want);
    let error = pairs.fold(0.0f32, |a, (x, y)| a.max((x - y).abs()));
    println!("peak {peak}, largest difference {error:e}");
    assert!(peak > 0.1 && error < 2e-5 * peak, "{error} of {peak}");
}

// TRLC-LINKS: REQ-SND-600, REQ-SND-612
#[test]
fn a_module_file_describes_the_sound() {
    let b = run(&request("overdrive.dsp"));
    let m = Module::from_bytes(b.ohx.as_deref().unwrap()).unwrap();
    assert_eq!(Some(&m), b.module.as_ref());
    assert_eq!(m.meta.get("version"), Some("1.2.0"));
    assert_eq!(m.meta.get("module"), Some("org.openhelix.user.test-drive"));
    assert_eq!(m.meta.get("tags"), Some("soft,blues"));
    let labels: Vec<String> = m.labels().into_iter().map(|(l, _)| l).collect();
    assert_eq!(labels, ["Drive", "Tone", "Level", "Fat"]);
    assert!(m.ui.contains(r#""label":"Out","widget":"meter""#));
    assert!(m
        .provenance
        .notes
        .contains("filters.lib: MIT-style STK-4.3 license"));
}

// TRLC-LINKS: REQ-SND-622
#[test]
fn the_source_in_a_module_builds_the_same_module() {
    let mut r = request("overdrive.dsp");
    r.source = r.source.replace(
        "import(\"stdfaust.lib\");",
        "import(\"stdfaust.lib\"); import(\"own.lib\");",
    );
    r.source = r.source.replace("ma.tanh", "own_clip");
    r.source
        .push_str("\n//@file own.lib\nimport(\"stdfaust.lib\"); own_clip = ma.tanh;\n");
    let m = module(&r);
    let carried = String::from_utf8(m.source.clone().unwrap()).unwrap();
    let again = module(&Request {
        source: carried,
        ..r.clone()
    });
    assert_eq!(again.image, m.image);
    r.include_source = false;
    assert_eq!(module(&r).source, None);
}

// TRLC-LINKS: REQ-SND-603
#[test]
fn presets_are_checked_and_embedded() {
    let mut r = request("overdrive.dsp");
    let id = "org.openhelix.user.test-drive";
    let presets = |v: &str| {
        format!(r#"{{"v":1,"module":"{id}","presets":[{{"name":"Hot","params":{{{v}}}}}]}}"#)
    };
    r.presets = Some(presets(r#""Drive":35"#));
    assert_eq!(module(&r).presets, r.presets);
    for (values, fault) in [
        (r#""Drive":99"#, "0..40"),
        (r#""Gain":1"#, "no control Gain"),
    ] {
        r.presets = Some(presets(values));
        assert!(refusal(&r).contains(fault));
    }
}

// TRLC-LINKS: REQ-SND-613
#[test]
fn a_fault_in_the_source_is_located() {
    let b = run(&faust("process = _ : nothing;"));
    let d = b.diagnostics.last().unwrap();
    assert_eq!(
        (d.severity, d.line, d.file.as_str()),
        (Severity::Error, 3, "t.dsp")
    );
    let b = run(&Request {
        source: "/* declare helix_class \"utility\"; */\n#include \"block.h\"\nint x = ;\n".into(),
        ..Request::new("", Lang::C, "t")
    });
    let d = b.diagnostics.last().unwrap();
    assert_eq!((d.line, d.file.as_str()), (3, "t.c"), "{d:?}");
}

// TRLC-LINKS: REQ-SND-610, REQ-SND-624
#[test]
fn sounds_a_module_cannot_be_are_refused() {
    let cases = [
        ("process = 1 : !;", "no output"),
        ("process = si.bus(5);", "5 inputs"),
        ("process = _;\neffect = _;", "nvoices"),
    ];
    for (text, fault) in cases {
        let e = refusal(&faust(text));
        assert!(e.contains(fault), "{text}: {e}");
    }
    let no_licence = faust("process = _;").source.replace("license", "licence");
    let r = Request::new(no_licence, Lang::Faust, "t");
    assert!(refusal(&r).contains("must declare license"));
    // a GPL function in an MIT sound
    let gpl = "g = library(\"g.lib\"); process = g.f;\n//@file g.lib\ndeclare f license \"GPLv3\"; f = *(2);";
    assert!(refusal(&faust(gpl)).contains("must be GPL-3.0-or-later"));
    // the standard library declares this one with the other spelling
    let max = "process = _ <: _*0.5,_*0.25 : ba.parallelMax(2);";
    assert!(refusal(&faust(max)).contains("basics.lib/parallelMax:licence"));
}

/// A C sound that takes `words` of internal memory.
fn heavy(words: u32, declare: &str) -> Request {
    let sized = |more: u32| {
        let mut r = request("gain.c");
        r.source = r
            .source
            .replace("float gain;", &format!("float gain, more[{more}];"))
            .replace("/* declare", &format!("/* {declare}\n * declare"));
        r
    };
    let least = module(&sized(1)).image;
    sized(1 + words - least.state_int - least.bss - least.data.len() as u32)
}

// TRLC-LINKS: REQ-SND-066, REQ-SND-623
#[test]
fn a_module_over_a_limit_is_refused_unless_experimental() {
    let most = limits::NORMAL.internal;
    assert!(run(&heavy(most, "")).module.is_some());
    let mut r = heavy(most + 1, "");
    let e = refusal(&r);
    assert!(
        e.contains(&format!("the limit is {most}")) && e.contains("helix_size"),
        "{e}"
    );
    r.experimental = true;
    let b = run(&r);
    let m = b.module.unwrap_or_else(|| panic!("{:?}", b.diagnostics));
    assert!(m.experimental);
    assert!(b
        .diagnostics
        .iter()
        .any(|d| d.severity == Severity::Warning));
}

/// The unit and the studio know only the memory that the file names: what a sound asks for beside its state is refused,
/// whenever it asks, and in a trial too.
// TRLC-LINKS: REQ-SND-436
#[test]
fn internal_memory_beside_the_state_is_refused() {
    let asks = |(place, leave): (&str, &str), region: &str| {
        let mut r = request("gain.c");
        let ask = format!(
            "{place}\n    if (!mem_alloc(100u * sizeof(float), {region}))\n        {leave};"
        );
        assert!(r.source.contains(place));
        r.source = r.source.replace(place, &ask);
        r
    };
    let init = ("(void)s;", "return 0");
    let block = ("s->above = above;", "return");
    for (place, words) in [
        (init, "takes 100 words"),
        (block, "words of internal memory"),
    ] {
        let mut r = asks(place, "MEM_INT");
        for experimental in [false, true] {
            r.experimental = experimental;
            let e = refusal(&r);
            assert!(e.contains(words) && e.contains("its state"), "{e}");
        }
    }
    let m = run(&asks(init, "MEM_EXT")).module.expect("a sound");
    assert_eq!((m.image.state_int, m.image.state_ext), (3, 100));
}

// TRLC-LINKS: REQ-SND-084
#[test]
fn an_unfinished_sound_is_marked_and_checked_like_any_other() {
    const DECLARED: &str = "declare helix_unfinished \"1\";";
    const DESCRIBED: &str = "declare helix_unfinished \"1\";\n * declare description \"Clicks.\";";
    let most = limits::NORMAL.internal;
    let marks = |r: &Request| {
        let m = module(r);
        [m.experimental, m.unfinished]
    };
    assert_eq!(marks(&heavy(most, DESCRIBED)), [false, true]);
    let mut over = heavy(most + 1, DESCRIBED);
    let e = refusal(&over);
    assert!(e.contains(&format!("the limit is {most}")), "{e}");
    over.experimental = true;
    assert_eq!(marks(&over), [true, true]);
    let refused = |declare: &str| {
        let mut r = request("gain.c");
        let with = format!("/* {declare}\n * declare");
        r.source = r.source.replace("/* declare", &with);
        refusal(&r)
    };
    let e = refused(DECLARED);
    assert!(e.contains("no description"), "{e}");
    let e = refused(&DESCRIBED.replace('1', "yes"));
    assert!(e.contains("helix_unfinished must be 1"), "{e}");
    let mut faust = faust("process = _;");
    faust.source += "\ndeclare helix_unfinished \"1\";\ndeclare description \"Clicks.\";\n";
    assert_eq!(marks(&faust), [false, true]);
}

// TRLC-LINKS: REQ-SND-627, REQ-SND-628
#[test]
fn a_large_sound_has_the_limits_of_a_whole_dsp() {
    const LARGE: &str = "declare helix_size \"large\";";
    let m = module(&heavy(limits::LARGE.internal, LARGE));
    assert_eq!((m.size, m.experimental), (Size::Large, false));
    assert_eq!(module(&request("gain.c")).size, Size::Normal);
    let e = refusal(&heavy(limits::LARGE.internal + 1, LARGE));
    assert!(e.contains("internal memory"), "{e}");
    let mut huge = request("gain.c");
    huge.source = huge
        .source
        .replace("/* declare", "/* declare helix_size \"huge\";\n * declare");
    let e = refusal(&huge);
    assert!(e.contains("normal, large or unit"), "{e}");
}

/// The unit sends a module only the events that it declares.
// TRLC-LINKS: REQ-SND-078
#[test]
fn an_event_function_needs_declared_events() {
    let mut r = request("gain.c");
    let line = " * declare events \"note_on\";\n";
    assert!(r.source.contains(line));
    r.source = r.source.replace(line, "");
    let e = refusal(&r);
    assert!(e.contains("declares no events"), "{e}");
}

// TRLC-LINKS: REQ-SND-076
#[test]
fn a_whole_unit_sound_is_built_for_both_dsps() {
    let m = module(&request("pair.c"));
    assert_eq!(m.size, Size::Unit);
    let parts: Vec<_> = m.parts().map(|i| (i.n_in, i.n_out, i.state_int)).collect();
    assert_eq!(parts, [(1, 2, 2), (2, 1, 6001)]);

    let input = soundc::measure::test_signal(8).concat();
    let take = Take {
        input: vec![input.clone()],
        blocks: 8,
        actions: vec![(0, Action::Param(0, 0.5))],
    };
    let out = render(&m, &take).unwrap();
    let error = out[0].iter().zip(&input).map(|(y, x)| (y - 0.6 * x).abs());
    assert_eq!((out.len(), out[0].len()), (1, input.len()));
    assert!(error.fold(0.0, f32::max) < 1e-6);
}

/// Each part is measured and held to the limits of a whole DSP; the messages say which part.
// TRLC-LINKS: REQ-SND-076
#[test]
fn both_parts_of_a_whole_unit_sound_are_checked() {
    let b = run(&request("pair.c"));
    for dsp in ["DSP 1: ", "DSP 2: "] {
        let says = |d: &&soundc::Diagnostic| d.message.starts_with(dsp);
        let note = b.diagnostics.iter().find(says).expect(dsp);
        assert!(note.message.contains("cycles per block"));
    }
    for (part, words) in [("#define WORDS 6000u", 6000), ("#define WORDS 1u", 1)] {
        let mut r = request("pair.c");
        let heavy = limits::LARGE.internal + 1;
        let define = part.replace(&words.to_string(), &heavy.to_string());
        r.source = r.source.replace(part, &define);
        let e = refusal(&r);
        assert!(e.contains("internal memory"), "{e}");
    }
    let mut faust = request("overdrive.dsp");
    faust.source += "\ndeclare helix_size \"unit\";\n";
    let e = refusal(&faust);
    assert!(e.contains("must be written in C"), "{e}");
}

/// A module may take the last cycle and the last instruction of its limits, and no more.
// TRLC-LINKS: REQ-SND-067
#[test]
fn a_module_may_take_all_its_limits_allow() {
    let mut m = module(&request("gain.c"));
    let code = m.image.code[0];
    for (size, max) in [(Size::Normal, limits::NORMAL), (Size::Large, limits::LARGE)] {
        (m.size, m.cycles) = (size, max.cycles);
        m.image.code.resize(max.code as usize, code);
        assert_eq!(soundc::over_limits(&m), [""; 0], "{size:?}");
        m.cycles += 1;
        m.image.code.push(code);
        assert_eq!(soundc::over_limits(&m).len(), 2, "{size:?}");
    }
}

/// As above, for either part of a sound that has both DSPs.
// TRLC-LINKS: REQ-SND-067, REQ-SND-076
#[test]
fn each_part_may_take_all_that_a_dsp_allows() {
    let mut full = module(&request("pair.c"));
    full.cycles = limits::LARGE.cycles;
    let code = full.image.code[0];
    let images = |m: &mut Module| -> [soundpack::dspx::Image; 2] {
        [m.image.clone(), m.second.take().unwrap()]
    };
    for part in 0..2 {
        let with = |instructions: u32| {
            let mut m = full.clone();
            let mut both = images(&mut m);
            both[part].code.resize(instructions as usize, code);
            let [first, second] = both;
            (m.image, m.second) = (first, Some(second));
            soundc::over_limits(&m)
        };
        assert_eq!(with(limits::LARGE.code), [""; 0], "part {part}");
        assert_eq!(with(limits::LARGE.code + 1).len(), 1, "part {part}");
    }
    full.cycles += 1;
    assert_eq!(soundc::over_limits(&full).len(), 1);
}

// TRLC-LINKS: REQ-SND-620, REQ-SND-621
#[test]
fn a_build_measures_the_worst_block() {
    let m = module(&request("gain.c"));
    assert!((50..2000).contains(&m.cycles), "{}", m.cycles);
    let e = refusal(&faust("process = /(hslider(\"Div\", 1, 0, 1, 0.1));"));
    assert!(e.contains("not a number") && e.contains("Div=0"), "{e}");
}

/// The gain module with work in idle() alone: `steps` of it in each call, which does no more once the
/// module plays.
// TRLC-LINKS: REQ-SND-079
fn idling(steps: u32) -> Request {
    let work = format!(
        "static int work(void *s)
{{
    volatile uint32_t k;
    (void)s;
    for (k = 0; k < {steps}u; k++) {{}}
    return 0;
}}
const blk_class"
    );
    let mut r = request("gain.c");
    r.source = r.source.replace("const blk_class", &work);
    r.source = r
        .source
        .replace("gain_event, 0, 0}", "gain_event, 0, work}");
    r
}

// TRLC-LINKS: REQ-SND-079, REQ-SND-620
#[test]
fn a_call_of_idle_fits_between_two_blocks() {
    // (the work costs no less than 5 cycles a step)
    let dear = limits::IDLE_CYCLES / 5;
    let e = refusal(&idling(dear));
    assert!(e.contains("cycles in one call of idle"), "{e}");
    let within = module(&idling(dear / 10)).cycles;
    assert!(within.abs_diff(module(&request("gain.c")).cycles) < 50);
    let mut r = idling(dear);
    r.experimental = true;
    assert!(run(&r).diagnostics.iter().any(|d| d.message == e));
}

/// The ranges, the default and the flags of a module in C stand in its table and in its description.
// TRLC-LINKS: REQ-SND-087
#[test]
fn the_two_tables_of_a_c_module_agree() {
    let row = "{0.0f, 2.0f, 1.0f, PF_SMOOTH}";
    let with = |changed: &str| {
        let mut r = request("gain.c");
        assert!(r.source.contains(row));
        r.source = r.source.replace(row, changed);
        r
    };
    let ramps = |changed: &str| module(&with(changed)).params[0].flags & PF_SMOOTH;
    let own = ["{-0.0f, 2.0f, 1.0f, 1u}", "{0.0f, 2.0f, 1.0f, 0u}"].map(ramps);
    assert_eq!(own, [PF_SMOOTH, 0]); // it may smooth the value itself
    for (changed, field) in [
        ("{0.5f, 2.0f, 1.0f, PF_SMOOTH}", "min is 0.5 in"),
        ("{0.0f, 1.5f, 1.0f, PF_SMOOTH}", "max is 1.5 in"),
        ("{0.0f, 2.0f, 0.5f, PF_SMOOTH}", "the default is 0.5 in"),
        (
            "{0.0f, 2.0f, 1.0f, PF_INT}",
            "the sum of its PF_ flags is 2 in",
        ),
    ] {
        let e = refusal(&with(changed));
        assert!(e.starts_with("Gain: ") && e.contains(field), "{e}");
    }
}

/// The gain module with a loop of `steps` at the start of its function `name`.
// TRLC-LINKS: REQ-SND-088
fn looping(name: &str, steps: u32) -> Request {
    let mut r = request("gain.c");
    let (before, rest) = r.source.split_once(&format!("gain_{name}(")).unwrap();
    let (head, body) = rest.split_once("\n{\n").unwrap();
    let work = format!("volatile uint32_t k = 0u;\n    while (k < {steps}u) k++;\n");
    r.source = format!("{before}gain_{name}({head}\n{{\n    {work}{body}");
    r
}

// TRLC-LINKS: REQ-SND-088
#[test]
fn a_sound_that_never_ends_is_refused() {
    let never = |r: &Request, function: &str| {
        let e = refusal(r);
        assert!(e.contains(&format!("never ends: its {function}")), "{e}");
    };
    // the loops have a way out, or the code would be refused before it runs
    for function in ["init", "param", "process", "event"] {
        never(&looping(function, u32::MAX), function);
    }
    never(&idling(u32::MAX), "idle");
    // under the limit it ends, over it does not: a step of the loop takes 10 to 14 cycles, by compiler
    let steps = |percent: u32| limits::RETURN_CYCLES / 1000 * percent;
    module(&looping("init", steps(70)));
    never(&looping("init", steps(102)), "init");
}

// TRLC-LINKS: REQ-SND-069
#[test]
fn a_module_that_plays_an_item_says_what_the_item_adds() {
    let says = |meta: &str, text: &str| {
        let control = format!("process = *(nentry(\"Item{meta}\", 0, 0, 65535, 1) > 0);");
        let notes = run(&faust(&control)).diagnostics;
        let added = |m: &str| m.contains(text) && m.contains("not in the cycles");
        let mut notes = notes.iter().filter(|d| d.severity == Severity::Info);
        notes.any(|d| added(&d.message))
    };
    let response = format!("an impulse response adds {}", limits::IR_CYCLES);
    assert!(says("[resource:ir]", &response));
    assert!(says("[resource:model]", "a neural model adds"));
    assert!(!says("[resource:ir]", "neural") && !says("", "adds"));
}

/// The unit counts the cycles without a response and a figure for the response.
// TRLC-LINKS: REQ-SND-071
#[test]
fn a_response_may_cost_no_more_than_the_unit_counts() {
    let with = |loaded: &str, empty: &str| {
        let mut r = request("response.c");
        for (name, steps) in [("LOADED", loaded), ("EMPTY", empty)] {
            let line = format!("#define {name} 1u");
            assert!(r.source.contains(&line));
            r.source = r.source.replace(&line, &format!("#define {name} {steps}"));
        }
        r
    };
    let mut r = with("1000u", "1u");
    let dearer_loaded = refusal(&r);
    let says = dearer_loaded.contains("with an impulse response: the unit counts");
    assert!(says, "{dearer_loaded}");
    let dearer_empty = module(&with("1u", "2000u")).cycles;
    assert!(dearer_empty > 2 * 2000, "{dearer_empty} cycles");
    r.experimental = true;
    let notes = run(&r).diagnostics;
    let warns = |d: &soundc::Diagnostic| d.severity == Severity::Warning;
    assert!(notes.iter().any(|d| warns(d) && d.message == dearer_loaded));
}

static STEPS: Mutex<Vec<(usize, usize)>> = Mutex::new(Vec::new());

/// Also with a response, which is measured a second time.
// TRLC-LINKS: REQ-SND-730
#[test]
fn a_measurement_tells_each_step_up_to_the_last() {
    for file in ["gain.c", "response.c", "pair.c"] {
        let mut r = request(file);
        r.progress = |done, of| STEPS.lock().unwrap().push((done, of));
        assert!(run(&r).module.is_some());
        let steps = std::mem::take(&mut *STEPS.lock().unwrap());
        let all = steps.len();
        assert!(steps.into_iter().eq((1..=all).map(|n| (n, all))), "{file}");
    }
}

// TRLC-LINKS: REQ-SND-070
#[test]
fn the_samples_a_module_plays_are_in_its_header() {
    let source = |samples: &str, meta: &str| {
        faust(&format!(
            "declare helix_ir_samples \"{samples}\"; process = *(nentry(\"Item{meta}\", 0, 0, 65535, 1) > 0);"
        ))
    };
    let ir = "[resource:ir]";
    for samples in [1, 1920, 144_000] {
        let m = module(&source(&samples.to_string(), ir));
        assert_eq!(m.ir_samples, samples);
    }
    for samples in ["0", "144001", "-1", "1920.5", "40 ms"] {
        let e = refusal(&source(samples, ir));
        assert!(e.contains("helix_ir_samples") && e.contains(samples), "{e}");
    }
    for meta in ["", "[resource:model]"] {
        assert!(refusal(&source("1920", meta)).contains("[resource:ir]"));
    }
}

// TRLC-LINKS: REQ-SND-601
#[test]
fn the_command_line_builds_checks_and_refuses_a_flipped_bit() {
    let soundc = |args: &[&str]| {
        let o = Command::new(env!("CARGO_BIN_EXE_soundc"))
            .args(args)
            .output()
            .unwrap();
        let text = [o.stdout, o.stderr].concat();
        (
            o.status.success(),
            String::from_utf8_lossy(&text).into_owned(),
        )
    };
    let dir = std::env::temp_dir().join(format!("soundc-cli-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("library/lib")).unwrap();
    std::fs::create_dir_all(dir.join("library/utility")).unwrap();
    let write = |f: &str, t: &str| std::fs::write(dir.join(f), t).unwrap();
    let path = |f: &str| dir.join(f).to_str().unwrap().to_string();
    write("library/lib/shared.lib", "half = *(0.5);");
    write(
        "library/utility/x.dsp",
        &format!("{HEAD}import(\"shared.lib\"); process = half;"),
    );
    let (source, file) = (path("library/utility/x.dsp"), path("x.ohx"));
    let (ok, text) = soundc(&["build", &source, "-o", &file]);
    assert!(ok, "{text}");
    assert!(soundc(&["check", &file]).0);
    let (ok, text) = soundc(&["source", &file]);
    assert!(ok && text.contains("//@file shared.lib"));
    let mut b = std::fs::read(&file).unwrap();
    let k = b.len() - 40;
    b[k] ^= 4;
    std::fs::write(&file, b).unwrap();
    let (ok, text) = soundc(&["check", &file]);
    assert!(!ok && text.contains("checksum mismatch"), "{text}");
    // -I, help and wrong use
    std::fs::rename(dir.join("library/lib"), dir.join("shared")).unwrap();
    assert!(!soundc(&["bench", &source, "-I", &path("none")]).0);
    assert!(soundc(&["bench", &source, "-I", &path("shared")]).0);
    assert!(soundc(&["--help"]).0 && !soundc(&["build"]).0 && !soundc(&["build", "--x"]).0);
    std::fs::remove_dir_all(&dir).unwrap();
}

// TRLC-LINKS: REQ-SND-630
#[test]
fn library_patches_apply() {
    use soundc::faust::{patch_library, PATCHED};
    let lib = soundc::native::Process::find().unwrap().lib;
    let patched = PATCHED.map(|f| {
        let text = std::fs::read_to_string(lib.join(f)).unwrap();
        patch_library(f, &text)
    });
    assert!(patched[0].contains("SR = 48000.0;"));
    let count = |w: &str| patched[1].matches(w).count();
    assert_eq!((count("sin(2.0*ma.PI*"), count("cos(2.0*ma.PI*")), (2, 2));
    assert_eq!(patch_library("maths.lib", "x"), "x");
}

// TRLC-LINKS: REQ-SND-631
#[test]
fn a_rendered_file_holds_the_notes() {
    let file = std::env::temp_dir().join(format!("soundc-{}.wav", std::process::id()));
    let out = Command::new(env!("CARGO_BIN_EXE_soundc"))
        .arg("render")
        .arg(sounds().join("kit.dsp"))
        .args(["--seconds", "0.1", "--set", "level=0.5"])
        .args(["--note", "36:0.5:0.05", "--note", "38:1:0.02", "-o"])
        .arg(&file)
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let w = soundconv::wav::parse(&std::fs::read(&file).unwrap()).unwrap();
    std::fs::remove_file(&file).unwrap();
    // 0.05 s is in block 75, 0.02 s in block 30
    let block = |c: usize, b: usize| w.channels[c][b * 32];
    assert_eq!((w.sample_rate, w.channels[0].len()), (48000, 4800));
    assert_eq!([block(0, 74), block(0, 75), block(0, 76)], [0.0, 0.25, 0.0]);
    assert_eq!([block(1, 29), block(1, 30), block(1, 31)], [0.0, 1.0, 0.0]);
}

// TRLC-LINKS: REQ-SND-611
#[test]
fn the_c_sound_carries_its_header() {
    let m = module(&request("gain.c"));
    assert!(String::from_utf8(m.source.unwrap())
        .unwrap()
        .contains("//@file scale.h"));
    assert_eq!((m.emits, m.image.events), (2, 2));
    assert!(sounds().join("gain.ui.json").exists());
}
