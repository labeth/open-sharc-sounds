// ENGMODEL-OWNER-UNIT: FU-SND-SOUNDC
//! The stack a module can use, from its assembly. The engine and the modules share one stack, and the
//! memory of the sounds lies directly under it, so the words of the deepest chain of calls count.
//!
//! The compiler reserves the frame of a function with one `MODIFY(I7, -words)`, and a call pushes the
//! frame pointer and the return address (docs/abi.md of the toolchain). Anything else that moves the
//! stack pointer, a function that calls itself and a call through a pointer are not followed: they are
//! refused.

use soundpack::limits::{IMPORT_STACK_WORDS, STACK_WORDS};
use std::collections::BTreeMap;

/// Words that a call pushes.
const CALL: u32 = 2;

/// A function of the assembly.
#[derive(Debug, Default)]
struct Function<'a> {
    frame: u32,
    calls: Vec<&'a str>,
    /// The first instruction with an effect on the stack that is not known.
    unknown: Option<&'a str>,
}

/// The deepest chain of calls that begins with a function: its words, and the function with the
/// largest frame in it.
#[derive(Debug, Clone, Copy)]
struct Chain<'a> {
    words: u32,
    largest: (u32, &'a str),
}

/// The functions of an assembly text, by name.
// TRLC-LINKS: REQ-SND-085
fn functions(asm: &str) -> BTreeMap<&str, Function<'_>> {
    let mut all = BTreeMap::new();
    let mut name = "";
    for l in asm.lines().map(str::trim) {
        if let Some(rest) = l.strip_prefix(".type ") {
            name = rest.strip_suffix(", @function;").unwrap_or(name);
            continue;
        }
        let f: &mut Function = all.entry(name).or_default();
        // (the instructions of a bundle stand on one line)
        for part in l.split(';').flat_map(|i| i.split(", ")) {
            f.calls.extend(called(part));
        }
        for i in l.split_inclusive(';') {
            f.read(i.trim());
        }
    }
    all
}

/// The function an instruction calls or goes on in.
// TRLC-LINKS: REQ-SND-085
fn called(i: &str) -> Option<&str> {
    let at = i.find("CALL ").map(|k| k + 5);
    let to = &i[at.or_else(|| i.find("JUMP ").map(|k| k + 5))?..];
    let name = to.split([' ', ';']).next()?;
    // (the routines that save and restore registers take no stack)
    let own = [".L", "(", "__sharc_save_", "__sharc_restore_"];
    let own = own.iter().any(|k| name.starts_with(k));
    (!own).then_some(name)
}

impl<'a> Function<'a> {
    /// Notes what an instruction does to the stack pointer, and a jump through a register.
    // TRLC-LINKS: REQ-SND-085
    fn read(&mut self, i: &'a str) {
        let moved = i.split_once("MODIFY(I7, ").map(|(_, by)| by);
        let words = moved.and_then(|by| by.split(')').next()?.parse::<i32>().ok());
        if let Some(w) = words {
            self.frame += w.min(0).unsigned_abs();
        } else if moved.is_some() || moves_stack(i) || jumps_away(i) {
            self.unknown.get_or_insert(i);
        }
    }
}

/// Whether an instruction sets the stack pointer, or pushes something else than a call does.
// TRLC-LINKS: REQ-SND-085
fn moves_stack(i: &str) -> bool {
    let of_call = ["DM(I7, M7) = R2", "DM(I7, M7) = PC"];
    let push = i.contains("(I7, ") && !of_call.iter().any(|p| i.contains(p));
    push || i.contains("I7 = ")
}

/// Whether an instruction jumps to an address in a register; a return does so through I12.
// TRLC-LINKS: REQ-SND-085
fn jumps_away(i: &str) -> bool {
    let through = |k: &str| i.contains(k) && !i.contains("(M14, I12)");
    through("JUMP (") || through("CALL (")
}

/// Walks the calls of a module.
struct Walk<'a> {
    all: BTreeMap<&'a str, Function<'a>>,
    done: BTreeMap<&'a str, Chain<'a>>,
    /// The functions between the first one and the one looked at.
    open: Vec<&'a str>,
}

impl<'a> Walk<'a> {
    /// The deepest chain that begins with `name`; a function of the engine takes at most
    /// [`IMPORT_STACK_WORDS`].
    // TRLC-LINKS: REQ-SND-085
    fn chain(&mut self, name: &'a str) -> Result<Chain<'a>, Fault<'a>> {
        if let Some(c) = self.done.get(name) {
            return Ok(*c);
        }
        if self.open.contains(&name) {
            return Err((name, "calls itself, so its stack has no limit".into()));
        }
        let Some(f) = self.all.get(name) else {
            let words = CALL + IMPORT_STACK_WORDS;
            let largest = (0, name);
            return Ok(Chain { words, largest });
        };
        if let Some(i) = f.unknown {
            return Err((
                name,
                format!("uses the stack in a way that cannot be followed ({i})"),
            ));
        }
        let own = f.frame;
        self.open.push(name);
        let mut deepest = Chain {
            words: 0,
            largest: (own, name),
        };
        for next in f.calls.clone() {
            let c = self.chain(next)?;
            if c.words > deepest.words {
                deepest = c;
            }
        }
        self.open.pop();
        let c = Chain {
            words: CALL + own + deepest.words,
            largest: deepest.largest.max((own, name)),
        };
        self.done.insert(name, c);
        Ok(c)
    }
}

/// The function a message is about, by its name in the assembly, and the message.
type Fault<'a> = (&'a str, String);

/// Words of stack that a module uses at most; an error if they have no limit or are over that of a
/// module.
// TRLC-LINKS: REQ-SND-085
fn checked(asm: &str) -> Result<u32, Fault<'_>> {
    let all = functions(asm);
    let names: Vec<&str> = all.keys().copied().collect();
    let mut walk = Walk {
        all,
        done: BTreeMap::new(),
        open: Vec::new(),
    };
    let mut most = 0;
    for name in names {
        let c = walk.chain(name)?;
        if c.words > STACK_WORDS {
            let (words, largest) = c.largest;
            let text = format!(
                "takes {words} of {} words of stack: a sound may use {STACK_WORDS}. Large arrays belong in the state",
                c.words
            );
            return Err((largest, text));
        }
        most = most.max(c.words);
    }
    Ok(most)
}

/// The line of a C text where a function is defined, with `#line` marks heeded.
// TRLC-LINKS: REQ-SND-085
fn defined<'a>(c: &'a str, file: &'a str, name: &str) -> Option<(&'a str, u32)> {
    let mut at = (file, 0);
    for l in c.lines() {
        if let Some(mark) = l.strip_prefix("#line ") {
            let (line, file) = mark.split_once(' ')?;
            at = (
                file.trim_matches('"'),
                line.parse::<u32>().ok()?.saturating_sub(1),
            );
            continue;
        }
        at.1 += 1;
        let own = !l.starts_with([' ', '/']) && !l.trim_end().ends_with(';');
        if own
            && [' ', '*']
                .iter()
                .any(|k| l.contains(&format!("{k}{name}(")))
        {
            return Some(at);
        }
    }
    None
}

/// Checks the stack of a module from its assembly; its C, called `file`, gives the line of a fault.
// TRLC-LINKS: REQ-SND-085
pub fn check(asm: &str, (c, file): (&str, &str)) -> Result<u32, String> {
    checked(asm).map_err(|(label, text)| {
        let name = label.strip_prefix('_').unwrap_or(label);
        match defined(c, file, name) {
            Some((file, line)) => format!("{file}:{line}: {name} {text}"),
            None => format!("{name} {text}"),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A function with a frame of `words` and these instructions.
    fn function(name: &str, words: u32, body: &str) -> String {
        format!("    .type _{name}, @function;\n_{name}:\n    MODIFY(I7, -{words});\n{body}\n    JUMP (M14, I12) (DB);\n    RFRAME;\n")
    }

    fn call(name: &str) -> String {
        format!("    CJUMP _{name} (DB);\n    DM(I7, M7) = R2;\n    DM(I7, M7) = PC;\n")
    }

    // TRLC-LINKS: REQ-SND-085
    #[test]
    fn the_deepest_chain_counts() {
        let asm = function("a", 10, &(call("b") + &call("c")))
            + &function("b", 7, "")
            + &function("c", 3, &call("d"))
            + &function("d", 20, "    IF NE JUMP .L_d_1;");
        assert_eq!(checked(&asm), Ok(2 + 10 + 2 + 3 + 2 + 20));
        let own = function("a", 10, &call("sinf"));
        assert_eq!(checked(&own), Ok(2 + 10 + 2 + IMPORT_STACK_WORDS));
        let on = function("a", 10, "    JUMP _b (DB);") + &function("b", 7, "");
        assert_eq!(checked(&on), Ok(2 + 10 + 2 + 7));
    }

    // TRLC-LINKS: REQ-SND-085
    #[test]
    fn a_word_over_the_limit_names_the_largest_function() {
        let two = |words| function("a", 100, &call("b")) + &function("b", words, "");
        assert_eq!(checked(&two(STACK_WORDS - 104)), Ok(STACK_WORDS));
        let asm = two(STACK_WORDS - 103);
        let c = "/* From b() only. */ int x;\nstatic __attribute__((noinline)) void b(void)\n{\n}\n#line 7 \"x.h\"\nvoid c(void);\nvoid a(void)\n{\n    b();\n}\n";
        let e = check(&asm, (c, "t.c")).unwrap_err();
        assert!(e.starts_with("t.c:2: b takes 1497 of 1601 words"), "{e}");
        assert_eq!(defined(c, "t.c", "a"), Some(("x.h", 8)));
        assert_eq!(defined(c, "t.c", "c"), None);
    }

    // TRLC-LINKS: REQ-SND-085
    #[test]
    fn what_cannot_be_followed_is_refused() {
        let fault = |body: &str| {
            let asm = function("a", 1, body) + &function("b", 1, &call("a"));
            checked(&asm).unwrap_err().1
        };
        assert!(fault(&call("b")).contains("calls itself"));
        for body in [
            "    JUMP (M13, I13) (DB);",
            "    CALL (M13, I13);",
            "    MODIFY(I7, M4);",
            "    I7 = R4;",
            "    DM(I7, M7) = R5;",
            "    DM(I7, -1) = R5;",
            "    F1 = F2 + F3, DM(I7, M7) = R5;",
        ] {
            assert!(fault(body).contains("cannot be followed"), "{body}");
        }
    }
}
