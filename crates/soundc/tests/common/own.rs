//! C modules written by the tests, without measuring (which is a matter of its own).

use super::run;
use soundc::{Built, Lang, Request, Severity};

/// The parameters of [`module`].
const UI: &str = r#"[{"type": "vgroup", "label": "", "items": [
{"type": "hslider", "label": "A", "varname": "a", "init": 1, "min": 0, "max": 1, "step": 0.1},
{"type": "hslider", "label": "B", "varname": "b", "init": 1, "min": 0, "max": 1, "step": 0.1}]}]"#;

/// The request for a source; a C module has two parameters.
pub fn asked(source: &str, lang: Lang) -> Request {
    let mut r = Request::new(source, lang, "t");
    r.measure = false;
    if lang == Lang::C {
        r.ui = Some(UI.into());
    }
    r
}

pub fn built(source: &str, lang: Lang) -> Built {
    run(&asked(source, lang))
}

/// A C module with a state, an init and a process of these texts, and two parameters.
pub fn module(state: &str, init: &str, process: &str) -> String {
    format!(
        "/* declare helix_class \"utility\";
 * declare author \"a\";
 * declare license \"MIT\"; */
#include \"block.h\"
typedef struct {{ {state} }} st; static const blk_param prm[2] = {{ {{0, 1, 1, 0}}, {{0, 1, 1, 0}} }};
static int init(void *p) {{ st *s = p; (void)s; {init} return 1; }}
static void param(void *p, uint32_t i, float v) {{ (void)p, (void)i, (void)v; }}
static void process(void *p, float *const *in, float *const *out, uint32_t n) {{
st *s = p; uint32_t i; (void)s, (void)in;
{process}
for (i = 0; i < n; i++) out[0][i] = 0.0f; }}
const blk_class module_class = {{
.n_in = 1, .n_out = 1, .n_params = 2, .params = prm, .state_size = sizeof(st), .init = init, .param = param, .process = process }};
"
    )
}

/// The line of `process`' own text in [`module`].
pub const LINE: u32 = 10;

pub fn c(state: &str, init: &str, process: &str) -> Built {
    built(&module(state, init, process), Lang::C)
}

pub fn accepted(b: &Built) {
    assert!(b.module.is_some(), "{:?}", b.diagnostics);
    assert!(
        b.diagnostics.iter().all(|d| d.severity == Severity::Info),
        "{:?}",
        b.diagnostics
    );
}

/// The message of a refused C module, which is about the line of `process`' text.
pub fn refused(b: &Built) -> String {
    assert!(b.module.is_none() && b.ohx.is_none(), "{:?}", b.diagnostics);
    let d = b.diagnostics.last().unwrap();
    assert_eq!((d.severity, d.line), (Severity::Error, LINE), "{d:?}");
    d.message.clone()
}
