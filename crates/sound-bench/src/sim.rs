// ENGMODEL-OWNER-UNIT: FU-SND-BENCH
//! Build-and-run harness: assembles kernel sources (and optionally C through `sharc-cc`), links
//! them with a call stub for the ADSP-21469 memory map, loads the image into the `sharc`
//! simulator and calls kernel functions with the `sharc-cc` ABI (docs/abi.md of
//! open-sharc-toolchain): arguments in R4, R8, R12, then on the stack.
//!
//! Cycle counts are the simulator's core cycle counter (instruction cycles plus the stalls
//! that `sharc` models from the PGR); the stub's own overhead is measured once with an empty
//! function and subtracted.

use crate::periph::PerBus;
use sharc::Sharc;
use sharc_obj::{Object, Width};

/// Core clock assumed for budgets (Hz). The ADSP-21469 data sheet's maximum CCLK is 450 MHz;
/// the board's PMCTL setting decides the real value (see docs/budgets.md).
pub const CCLK_HZ: u64 = 450_000_000;

/// The call stub. `__t_target` holds the function address, `__t_args` up to 16 argument words
/// (first three go to R4/R8/R12, the rest are copied to the stack in order).
pub const STUB: &str = r#"
    .section .data;
    .global __t_args;
__t_args:
    .space 16;
    .global __t_ret;
__t_ret:
    .space 2;
    .global __t_nstack;
__t_nstack:
    .space 1;
    .global __t_target;
__t_target:
    .space 1;
    .section .text;
    .global _start;
_start:
    M5 = 0;
    M6 = 1;
    M7 = -1;
    M13 = 0;
    M14 = 1;
    M15 = -1;
    L0 = 0; L1 = 0; L2 = 0; L3 = 0; L4 = 0; L5 = 0; L6 = 0; L7 = 0;
    L8 = 0; L9 = 0; L10 = 0; L11 = 0; L12 = 0; L13 = 0; L14 = 0; L15 = 0;
    BIT SET MODE1 0x1011000;
    BIT CLR MODE1 0x8000;
    NOP;
    I7 = __stack_end;
    // leave room above the stack pointer for up to 16 stack argument words
    MODIFY(I7, -17);
    I6 = I7;
    I0 = __t_args;
    R4 = DM(I0, M6);
    R8 = DM(I0, M6);
    R12 = DM(I0, M6);
    R0 = DM(__t_nstack);
    R0 = PASS R0;
    IF EQ JUMP .Lt_call;
    I1 = MODIFY(I7, 1);
.Lt_copy:
    R1 = DM(I0, M6);
    DM(I1, M6) = R1;
    R0 = R0 - 1;
    IF NE JUMP .Lt_copy;
.Lt_call:
    I13 = DM(__t_target);
    NOP;
    NOP;
    .global __t_mark0;
__t_mark0:
    NOP;
    R2 = I6;
    I6 = I7;
    JUMP (M13, I13) (DB);
    DM(I7, M7) = R2;
    DM(I7, M7) = PC;
    .global __t_mark1;
__t_mark1:
    DM(__t_ret) = R0;
    DM(__t_ret + 1) = R1;
.Lt_halt:
    IDLE;
    JUMP .Lt_halt;
    .global __t_delay;
__t_delay:
    LCNTR = R4, DO .Lt_dl UNTIL LCE;
.Lt_dl:
    NOP;
    I12 = DM(-1, I6);
    JUMP (M14, I12) (DB);
    NOP;
    RFRAME;
    .global __t_empty;
__t_empty:
    I12 = DM(M7, I6);
    JUMP (M14, I12) (DB);
    NOP;
    RFRAME;
"#;

/// Sections the harness may allocate scratch buffers in after the linked data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bank {
    /// Block 1 (DM data), `.data`.
    B1,
    /// Block 2 (PM data), `.pmdata`.
    B2,
    /// Block 3 (`.data3`), below the stack.
    B3,
    /// External DDR2 (bank 0 at 0x200000, data sheet table 6).
    Ext,
}

impl Bank {
    // TRLC-LINKS: REQ-SND-020
    fn index(self) -> usize {
        match self {
            Bank::B1 => 0,
            Bank::B2 => 1,
            Bank::B3 => 2,
            Bank::Ext => 3,
        }
    }
    // TRLC-LINKS: REQ-SND-020
    fn range(self) -> (u32, u32) {
        match self {
            Bank::B1 => (0xB2000, 0xBE000),
            Bank::B2 => (0xC0000, 0xC8000),
            Bank::B3 => (0xE0000, 0xE7800),
            Bank::Ext => (0x20_0000, 0x40_0000),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Program {
    pub exe: Object,
}

impl Program {
    // TRLC-LINKS: REQ-SND-020
    pub fn sym(&self, n: &str) -> Option<u32> {
        self.exe
            .symbols
            .iter()
            .find(|s| s.name == n)
            .map(|s| s.value)
    }
    /// Words of code (48-bit) and data (32-bit) per section, for memory reports.
    // TRLC-LINKS: REQ-SND-020
    pub fn section_sizes(&self) -> Vec<(String, u32, usize)> {
        self.exe
            .sections
            .iter()
            .map(|s| (s.name.clone(), s.addr, s.size as usize))
            .collect()
    }
}

/// A source file for [`build`].
#[derive(Debug)]
pub enum Src<'a> {
    Asm(&'a str, &'a str),
    C(&'a str, &'a str),
}

/// Assembles (compiling C first) and links the sources with the stub.
// ENGMODEL-LINKS: FLOW-SND-BENCH-MEASURE
// TRLC-LINKS: REQ-SND-011, REQ-SND-020
pub fn build(srcs: &[Src]) -> Result<Program, String> {
    let mut texts: Vec<(String, String)> = vec![("stub.s".into(), STUB.into())];
    for s in srcs {
        texts.push(source_text(s)?);
    }
    let mut inputs = Vec::new();
    for (name, text) in &texts {
        inputs.push(assemble(name, text)?);
    }
    let mem = sharc_ld::memory::MemoryMap::parse(MEMMAP).map_err(|e| format!("{:?}", e))?;
    let out =
        sharc_ld::link(&inputs, &mem, &sharc_ld::Options::default()).map_err(|e| e.to_string())?;
    Ok(Program { exe: out.exe })
}

/// The assembly text (file name, source) of one [`Src`].
// TRLC-LINKS: REQ-SND-020
fn source_text(s: &Src) -> Result<(String, String), String> {
    match s {
        Src::Asm(n, t) => Ok((n.to_string(), t.to_string())),
        #[cfg(feature = "cc")]
        Src::C(n, t) => compile_c(n, t),
        #[cfg(not(feature = "cc"))]
        Src::C(n, _) => Err(format!("{}: built without the `cc` feature", n)),
    }
}

/// `sharc-cc` command-line arguments for the C source `n` with text `t`.
// TRLC-LINKS: REQ-SND-020
#[cfg(feature = "cc")]
fn cc_args(n: &str, t: &str) -> Vec<String> {
    // extra flags: a `// sharc-cc-flags: ...` line in the source (e.g. -fdouble64)
    let extra: Vec<String> = t
        .lines()
        .filter_map(|l| l.trim().strip_prefix("// sharc-cc-flags:"))
        .flat_map(|f| f.split_whitespace().map(String::from).collect::<Vec<_>>())
        .collect();
    let mut args = extra;
    args.extend([
        "-I".to_string(),
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../open-sharc-toolchain/crates/libsharc-rt/src"
        )
        .to_string(),
        "-I".to_string(),
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../open-helixlt-sdk/crates/adsp2146x-defs/include"
        )
        .to_string(),
        "-I".to_string(),
        concat!(env!("CARGO_MANIFEST_DIR"), "/../sound-dsp/c").to_string(),
        n.to_string(),
    ]);
    args
}

/// Compiles one C source to assembly.
// TRLC-LINKS: REQ-SND-020
#[cfg(feature = "cc")]
fn compile_c(n: &str, t: &str) -> Result<(String, String), String> {
    let args = cc_args(n, t);
    let o = sharc_cc::driver::parse_args(&args).map_err(|e| format!("{}: {}", n, e))?;
    let m = sharc_cc::c_to_sir(t, n, &o)?;
    let asm = sharc_cc::compile(&m).map_err(|e| format!("{}: {:?}", n, e))?;
    Ok((format!("{}.s", n), asm))
}

/// Assembles one source into a linker input.
// TRLC-LINKS: REQ-SND-011
fn assemble(name: &str, text: &str) -> Result<sharc_ld::Input, String> {
    let (obj, d) = sharc_as::assemble_str(name, text, &sharc_as::Options::default());
    // the assembler's loop check (PGR 4-54..4-75: branches, calls and returns near a DO
    // loop end) is enforced: any of its warnings fails the build
    if !d.warnings.is_empty() {
        return Err(format!("{}: {}", name, d.warnings.join("\n")));
    }
    match obj {
        Some(o) => Ok(sharc_ld::Input {
            name: name.to_string(),
            obj: o,
        }),
        None => Err(format!("{}: {}", name, d.errors.join("\n"))),
    }
}

const MEMMAP: &str = include_str!("../mem/bench21469.mem");

/// What the error of a call that takes more than [`Dsp::limit`] says.
pub const NO_RETURN: &str = "does not return";

/// A loaded simulator with a bump allocator over the free internal memory.
#[derive(Debug)]
pub struct Dsp {
    pub s: Sharc,
    /// On-chip peripherals (accelerators, DMA) behind the I/O processor space.
    pub bus: PerBus,
    pub prog: Program,
    next: [u32; 4],
    overhead: u64,
    /// Most cycles of a call; one that takes more is an error.
    pub limit: u64,
}

/// Loads the allocated sections of `prog` into `s`; returns the first free (even) word of each
/// [`Bank`] after the linked data.
// ENGMODEL-LINKS: STATE-SND-BENCH-START-LOADED
// TRLC-LINKS: REQ-SND-400, REQ-SND-020
fn load_image(s: &mut Sharc, prog: &Program) -> Result<[u32; 4], String> {
    let mut next = [
        Bank::B1.range().0,
        Bank::B2.range().0,
        Bank::B3.range().0,
        Bank::Ext.range().0,
    ];
    for sec in &prog.exe.sections {
        // tool sections (e.g. `.wcet.loops`, loop bounds for timing analysis) are not
        // in memory: no load image (open-sharc-toolchain docs/object-format.md)
        if !sec.flags.alloc {
            continue;
        }
        bump_banks(&mut next, sec);
        load_section(s, sec)?;
    }
    for n in next.iter_mut() {
        *n = (*n + 1) & !1;
    }
    Ok(next)
}

/// Moves the allocation start of each internal bank holding `sec` past its end.
// TRLC-LINKS: REQ-SND-020
fn bump_banks(next: &mut [u32; 4], sec: &sharc_obj::Section) {
    let end = sec.addr + sec.size;
    for (k, b) in [Bank::B1, Bank::B2, Bank::B3].iter().enumerate() {
        let (lo, hi) = b.range();
        let inside = sec.addr >= lo && sec.addr < hi;
        if inside && sec.width == Width::W32 {
            next[k] = next[k].max(end);
        }
    }
}

/// Writes the load image of one section into the simulator's memory.
// TRLC-LINKS: REQ-SND-400
fn load_section(s: &mut Sharc, sec: &sharc_obj::Section) -> Result<(), String> {
    if sec.flags.nobits || sec.data.is_empty() {
        return Ok(());
    }
    match sec.width {
        Width::W48 => s
            .load_pm48(sec.addr, &sec.data)
            .map_err(|e| format!("{:?}", e))?,
        Width::W32 => {
            let w: Vec<u32> = sec.data.iter().map(|x| *x as u32).collect();
            s.write_dm32(sec.addr, &w).map_err(|e| format!("{:?}", e))?
        }
        w => return Err(format!("section {} width {:?}", sec.name, w)),
    }
    Ok(())
}

/// The stub's two cycle marks and the cycle counter seen at each (the function's cycles are
/// the difference).
struct Marks {
    m0: u32,
    m1: u32,
    c0: Option<u64>,
    c1: Option<u64>,
}

impl Marks {
    /// Single-step path: records the counter when the PC reaches a mark.
    // ENGMODEL-LINKS: TR-SND-BENCH-CALL-ENTER, TR-SND-BENCH-CALL-RETURN, EVT-SND-BENCH-MARK0, EVT-SND-BENCH-MARK1
    // TRLC-LINKS: REQ-SND-401
    fn note(&mut self, pc: u32, cycles: u64) {
        if pc == self.m0 && self.c0.is_none() {
            self.c0 = Some(cycles);
        }
        let at_m1 = pc == self.m1 && self.c0.is_some();
        if at_m1 && self.c1.is_none() {
            self.c1 = Some(cycles);
        }
    }

    /// Fast path: records the counter at a breakpoint; true once the function has returned.
    // ENGMODEL-LINKS: TR-SND-BENCH-CALL-ENTER, TR-SND-BENCH-CALL-RETURN, EVT-SND-BENCH-MARK0, EVT-SND-BENCH-MARK1
    // TRLC-LINKS: REQ-SND-401
    fn at_breakpoint(&mut self, pc: u32, cycles: u64) -> bool {
        if pc == self.m0 {
            self.c0.get_or_insert(cycles);
            return false;
        }
        if pc == self.m1 && self.c0.is_some() {
            self.c1.get_or_insert(cycles);
            return true;
        }
        false
    }
}

impl Dsp {
    // ENGMODEL-LINKS: SM-SND-BENCH-START, STATE-SND-BENCH-START-LOADED, STATE-SND-BENCH-START-READY, EVT-SND-BENCH-STUB-TIMED
    // TRLC-LINKS: REQ-SND-400, REQ-SND-401
    pub fn new(prog: &Program) -> Result<Dsp, String> {
        let mut s = Sharc::new(CCLK_HZ);
        // halt on undefined opcodes, unbacked memory and PGR loop rules with undefined
        // hardware behaviour (e.g. a CALL near a DO loop end returning without RTS (LR)),
        // as the build's loop check does statically
        s.strict = true;
        let next = load_image(&mut s, prog)?;
        let bus = PerBus::new(&mut s.side);
        let mut d = Dsp {
            s,
            bus,
            prog: prog.clone(),
            next,
            overhead: 0,
            limit: 4_000_000_000,
        };
        d.overhead = d.call("__t_empty", &[])?;
        d.start_clocks_and_ddr2()?;
        d.overhead = d.call("__t_empty", &[])?;
        Ok(d)
    }

    // TRLC-LINKS: REQ-SND-020
    pub fn sym(&self, n: &str) -> u32 {
        self.prog
            .sym(n)
            .unwrap_or_else(|| panic!("no symbol {}", n))
    }

    /// Allocates `n` words (even-aligned, for long-word/SIMD access) in `bank`.
    // TRLC-LINKS: REQ-SND-020
    pub fn alloc(&mut self, bank: Bank, n: usize) -> u32 {
        let k = bank.index();
        let a = self.next[k];
        let end = a + ((n as u32 + 1) & !1);
        assert!(
            end <= bank.range().1,
            "{:?} full: {} words requested",
            bank,
            n
        );
        self.next[k] = end;
        a
    }

    /// Words still free in `bank`.
    // TRLC-LINKS: REQ-SND-020
    pub fn free(&self, bank: Bank) -> u32 {
        bank.range().1 - self.next[bank.index()]
    }

    // TRLC-LINKS: REQ-SND-020, REQ-SND-010
    pub fn write_u32(&mut self, addr: u32, w: &[u32]) {
        if addr >= 0x20_0000 {
            let e = self.s.side.ext.as_mut().expect("external memory");
            for (k, v) in w.iter().enumerate() {
                assert!(
                    e.write(addr + k as u32, sharc::Width::W32, *v as u64),
                    "ext write"
                );
            }
            return;
        }
        self.s.write_dm32(addr, w).expect("write");
    }
    // TRLC-LINKS: REQ-SND-020, REQ-SND-010
    pub fn write_f32(&mut self, addr: u32, v: &[f32]) {
        let w: Vec<u32> = v.iter().map(|x| x.to_bits()).collect();
        self.write_u32(addr, &w);
    }
    // TRLC-LINKS: REQ-SND-020, REQ-SND-010
    pub fn read_u32(&mut self, addr: u32, n: usize) -> Vec<u32> {
        if addr >= 0x20_0000 {
            let e = self.s.side.ext.as_mut().expect("external memory");
            return (0..n as u32)
                .map(|k| e.read(addr + k, sharc::Width::W32).expect("ext read") as u32)
                .collect();
        }
        (0..n as u32)
            .map(|k| self.s.read_dm32(addr + k).expect("read"))
            .collect()
    }
    // TRLC-LINKS: REQ-SND-020, REQ-SND-010
    pub fn read_f32(&mut self, addr: u32, n: usize) -> Vec<f32> {
        self.read_u32(addr, n)
            .into_iter()
            .map(f32::from_bits)
            .collect()
    }
    /// Allocates and fills a buffer.
    // TRLC-LINKS: REQ-SND-020, REQ-SND-010
    pub fn put_f32(&mut self, bank: Bank, v: &[f32]) -> u32 {
        let a = self.alloc(bank, v.len());
        self.write_f32(a, v);
        a
    }

    /// Programs the PLL as the maker's DSP start-up code does (CLKIN 25 MHz, PLLM 18, PLLD /2 ->
    /// CCLK 450 MHz, PCLK 225 MHz; HWR ch. 23 bypass/lock sequence), makes external bank 0
    /// DDR2 (EPCTL B0SD) and runs the DDR2 power-up (DDR2CTL0.DDR2PSS) until the controller
    /// reports ready. Installs a DDR2 array as the external memory.
    // ENGMODEL-LINKS: STATE-SND-BENCH-START-PLL-BYPASS, STATE-SND-BENCH-START-PLL-LOCKED, STATE-SND-BENCH-START-DDR2-POWERUP, STATE-SND-BENCH-START-FAILED, TR-SND-BENCH-START-BYPASS, TR-SND-BENCH-START-LOCK, TR-SND-BENCH-START-DDR2, TR-SND-BENCH-START-READY, TR-SND-BENCH-START-WAIT, TR-SND-BENCH-START-FAIL, EVT-SND-BENCH-DELAY-DONE, EVT-SND-BENCH-DDR2-READY, EVT-SND-BENCH-DDR2-BUSY
    // TRLC-LINKS: REQ-SND-400, REQ-SND-405
    fn start_clocks_and_ddr2(&mut self) -> Result<(), String> {
        self.s.side.ext = Some(Box::new(sharc::ddr2::Ddr2X16::default()));
        let side = &mut self.s.side;
        self.bus.write_reg(0x2000, 18 | (1 << 15), side); // PLLM 18, bypass
        self.call("__t_delay", &[5000])?; // > 4096 CLKIN cycles in bypass
        let side = &mut self.s.side;
        self.bus.write_reg(0x2000, 18, side); // leave bypass: 2 x 18 x 25 MHz / 2
        self.call("__t_delay", &[1000])?;
        let side = &mut self.s.side;
        self.bus.write_reg(0x1801, 0x1, side); // EPCTL: bank 0 DDR2
        let c0 = self.bus.read_reg(0x1812, side);
        self.bus.write_reg(0x1812, c0 | (1 << 15), side); // DDR2CTL0: power-up
        for _ in 0..50 {
            if self.bus.per.ddr2_ready() {
                return Ok(());
            }
            self.call("__t_delay", &[4000])?;
        }
        Err("DDR2 controller did not become ready".into())
    }

    /// Calls `func(args)`; returns the cycles spent in the function (stub overhead removed).
    // TRLC-LINKS: REQ-SND-020, REQ-SND-401
    pub fn call(&mut self, func: &str, args: &[u32]) -> Result<u64, String> {
        Ok(self.call_ret(func, args)?.0)
    }

    /// Like [`Dsp::call`], also returning R0.
    // ENGMODEL-LINKS: SM-SND-BENCH-CALL, IF-SND-BENCH-CALL-ABI, STATE-SND-BENCH-CALL-IDLE, STATE-SND-BENCH-CALL-FAILED, TR-SND-BENCH-CALL-COUNT, TR-SND-BENCH-CALL-NO-ENTRY, TR-SND-BENCH-CALL-NO-RETURN, EVT-SND-BENCH-CORE-IDLE
    // TRLC-LINKS: REQ-SND-020, REQ-SND-401, REQ-SND-402
    pub fn call_ret(&mut self, func: &str, args: &[u32]) -> Result<(u64, u32), String> {
        self.prepare_call(func, args);
        let mut m = Marks {
            m0: self.sym("__t_mark0"),
            m1: self.sym("__t_mark1"),
            c0: None,
            c1: None,
        };
        if std::env::var("SOUND_BENCH_TRACE").is_ok() {
            self.install_trace();
        }
        let trace_regs = std::env::var("SOUND_BENCH_TRACE_REGS").is_ok();
        let step = std::env::var("SOUND_BENCH_STEP").is_ok();
        if self.s.trace.is_some() || trace_regs || step {
            // single steps: the trace modes, and SOUND_BENCH_STEP (the reference path; all 78
            // budgets of `sound-bench` are cycle-identical on both paths)
            self.run_stepped(func, &mut m, trace_regs)?;
        } else {
            self.run_fast(func, &mut m)?;
        }
        let (Some(c0), Some(c1)) = (m.c0, m.c1) else {
            return Err(format!("{}: did not return through the stub", func));
        };
        let r0 = self.s.read_dm32(self.sym("__t_ret")).unwrap();
        Ok(((c1 - c0).saturating_sub(self.overhead), r0))
    }

    /// Writes the call's target and arguments for the stub and points the core at it.
    // ENGMODEL-LINKS: IF-SND-BENCH-CALL-ABI, TR-SND-BENCH-CALL-START, STATE-SND-BENCH-CALL-PREPARED, EVT-SND-BENCH-CALL
    // TRLC-LINKS: REQ-SND-020
    fn prepare_call(&mut self, func: &str, args: &[u32]) {
        assert!(args.len() <= 16);
        let target = self.sym(func);
        let a = self.sym("__t_args");
        let mut buf = args.to_vec();
        buf.resize(16, 0);
        self.write_u32(a, &buf);
        let nstack = args.len().saturating_sub(3) as u32;
        let ns = self.sym("__t_nstack");
        self.write_u32(ns, &[nstack]);
        let t = self.sym("__t_target");
        self.write_u32(t, &[target]);
        self.s.core.pc = self.sym("_start");
        self.s.core.idle = false;
    }

    /// SOUND_BENCH_TRACE: prints every executed instruction.
    fn install_trace(&mut self) {
        self.s.trace = Some(Box::new(|e: &sharc::TraceEvent| {
            if let sharc::TraceEvent::Insn {
                pc, insn, cycle, ..
            } = e
            {
                eprintln!("{:>8} {:#07x} {}", cycle, pc, insn);
            }
        }));
    }

    /// One instruction; a simulator stop is an error of `func`.
    // ENGMODEL-LINKS: EVT-SND-BENCH-SIM-STOP
    // TRLC-LINKS: REQ-SND-402
    fn step_once(&mut self, func: &str) -> Result<(), String> {
        if let Err(e) = self.s.step(&mut self.bus) {
            return Err(format!(
                "{}: stopped: {:?} at {:#x}",
                func, e, self.s.core.pc
            ));
        }
        Ok(())
    }

    /// Runs the call in single steps until the stub's IDLE.
    // ENGMODEL-LINKS: STATE-SND-BENCH-CALL-IN-KERNEL, TR-SND-BENCH-CALL-STOP-KERNEL
    // TRLC-LINKS: REQ-SND-020, REQ-SND-402
    fn run_stepped(&mut self, func: &str, m: &mut Marks, trace_regs: bool) -> Result<(), String> {
        let mut steps = 0u64;
        while !self.s.core.idle {
            m.note(self.s.core.pc, self.s.side.cycles);
            steps += 1;
            if steps > 200_000_000 {
                return Err(format!("{func}: {NO_RETURN} (at {:#x})", self.s.core.pc));
            }
            if trace_regs {
                self.print_regs();
            }
            self.step_once(func)?;
        }
        Ok(())
    }

    /// SOUND_BENCH_TRACE_REGS: a few registers before each step.
    fn print_regs(&self) {
        let f = |pe: usize, n: usize| f32::from_bits((self.s.r40(pe, n) >> 8) as u32);
        eprintln!(
            "  pc={:#x} I1={:#x} I8={:#x} F0={} F4={} F8={} F12={} | S0={} S4={} S8={}",
            self.s.core.pc,
            self.s.reg(sharc::Ureg::parse("I1").unwrap()),
            self.s.reg(sharc::Ureg::parse("I8").unwrap()),
            f(0, 0),
            f(0, 4),
            f(0, 8),
            f(0, 12),
            f(1, 0),
            f(1, 4),
            f(1, 8)
        );
    }

    /// Runs the call on the simulator's fast tiers (predecoded blocks, JIT for hardware-loop
    /// bodies, SOUND_BENCH_NOJIT turns the JIT off), stopping at breakpoints on the two marks
    /// only (any stub with __t_mark0/1 works); after mark 1 the rest of the stub single-steps
    /// to its IDLE, where the step path stops too.
    // ENGMODEL-LINKS: STATE-SND-BENCH-CALL-IN-KERNEL, STATE-SND-BENCH-CALL-RETURNED
    // TRLC-LINKS: REQ-SND-020
    fn run_fast(&mut self, func: &str, m: &mut Marks) -> Result<(), String> {
        let st0 = self.s.stats;
        self.s.breakpoints = [m.m0, m.m1].into_iter().collect();
        self.s.jit = std::env::var("SOUND_BENCH_NOJIT").is_err();
        if self.s.core.pc == m.m0 {
            m.c0 = Some(self.s.side.cycles);
        }
        self.run_to_return(func, m)?;
        self.s.breakpoints.clear();
        if std::env::var("SOUND_BENCH_STATS").is_ok() {
            self.print_stats(func, st0);
        }
        // the stub's tail and IDLE in single steps, as the step path runs them, so the next
        // call starts at the same time (DDR2 refresh / row state / EP DMA phase)
        self.step_to_idle(func)
    }

    /// Fast-tier runs until mark 1 (after mark 0) or IDLE.
    // ENGMODEL-LINKS: TR-SND-BENCH-CALL-STOP-PREPARED, TR-SND-BENCH-CALL-STOP-KERNEL
    // TRLC-LINKS: REQ-SND-020, REQ-SND-402
    fn run_to_return(&mut self, func: &str, m: &mut Marks) -> Result<(), String> {
        let mut budget = self.limit;
        loop {
            let e = self.s.run(&mut self.bus, budget.min(10_000_000), None);
            if self.stop_ends_call(func, e.reason, m)? {
                break;
            }
            if self.s.core.idle {
                break; // a pending DDR2 refresh keeps run() from reporting Idle
            }
            budget = budget.saturating_sub(e.cycles.max(1));
            if budget == 0 {
                return Err(format!("{func}: {NO_RETURN} (at {:#x})", self.s.core.pc));
            }
        }
        Ok(())
    }

    /// Handles one fast-tier stop: true when the call is over, an error for a halt.
    // ENGMODEL-LINKS: EVT-SND-BENCH-SIM-STOP, EVT-SND-BENCH-MARK0, EVT-SND-BENCH-MARK1
    // TRLC-LINKS: REQ-SND-401, REQ-SND-402
    fn stop_ends_call(
        &self,
        func: &str,
        reason: sharc::Stop,
        m: &mut Marks,
    ) -> Result<bool, String> {
        match reason {
            sharc::Stop::Breakpoint(pc) => Ok(m.at_breakpoint(pc, self.s.side.cycles)),
            sharc::Stop::Idle => Ok(true),
            sharc::Stop::Budget => Ok(false),
            r => Err(format!(
                "{}: stopped: {:?} at {:#x}",
                func, r, self.s.core.pc
            )),
        }
    }

    /// SOUND_BENCH_STATS: instructions per simulator tier during the call.
    fn print_stats(&self, func: &str, st0: sharc::exec::TierStats) {
        let t = self.s.stats;
        eprintln!(
            "tiers {func}: block {} jit {} general {} step {} (ext {}) polled {}",
            t.block - st0.block,
            t.jit - st0.jit,
            t.general - st0.general,
            t.step - st0.step,
            t.step_ext - st0.step_ext,
            t.polled - st0.polled
        );
    }

    /// Single-steps to the stub's IDLE (at most 1024 instructions).
    // ENGMODEL-LINKS: TR-SND-BENCH-CALL-STOP-RETURNED
    // TRLC-LINKS: REQ-SND-402
    fn step_to_idle(&mut self, func: &str) -> Result<(), String> {
        let mut n = 0;
        while !self.s.core.idle {
            self.step_once(func)?;
            n += 1;
            if n > 1024 {
                return Err(format!(
                    "{}: no IDLE after the stub at {:#x}",
                    func, self.s.core.pc
                ));
            }
        }
        Ok(())
    }
}

/// Maximum absolute difference and the largest |reference| value.
// TRLC-LINKS: REQ-SND-010
pub fn max_err(got: &[f32], want: &[f32]) -> (f32, f32) {
    assert_eq!(got.len(), want.len());
    let mut e = 0f32;
    let mut m = 0f32;
    for (g, w) in got.iter().zip(want) {
        e = e.max((g - w).abs());
        m = m.max(w.abs());
        if !g.is_finite() {
            e = f32::INFINITY;
        }
    }
    (e, m)
}
