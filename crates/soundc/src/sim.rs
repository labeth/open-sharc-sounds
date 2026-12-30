// ENGMODEL-OWNER-UNIT: FU-SND-SOUNDC
//! Runs a module on the simulated ADSP-21469: placed by the loader's rules, called through its
//! `blk_class` as the engine does, with the engine's services from c/bench_rt.c.

use sharc_ld::memory::MemoryMap;
use sound_bench::sim::{Dsp, Program, NO_RETURN, STUB};
use soundpack::dspx::{self, Image};
use soundpack::{limits, Module};
use std::sync::OnceLock;

/// Samples of a block.
pub const BLOCK: usize = 32;
/// Default tempo, milli-bpm.
const MBPM: u32 = 120_000;

const CODE_AT: u32 = 0x8_C100;
const DATA_AT: u32 = 0xC_0000;
const IO_AT: u32 = 0xC_4000;
const INT: u32 = 0xE_0000;
const EXT: (u32, u32) = (0x20_0000, 0x38_0000);
/// Where [`Runner::load_response`] puts the response.
const RESPONSE: u32 = EXT.1;

/// The stub, the engine's services and the run-time library, with every import linked in.
// TRLC-LINKS: REQ-SND-633
fn runtime(block_size: usize) -> Result<Program, String> {
    static CACHE_32: OnceLock<Result<Program, String>> = OnceLock::new();
    static CACHE_16: OnceLock<Result<Program, String>> = OnceLock::new();
    if block_size == BLOCK {
        CACHE_32.get_or_init(|| link_runtime(BLOCK)).clone()
    } else {
        CACHE_16.get_or_init(|| link_runtime(block_size)).clone()
    }
}

// TRLC-LINKS: REQ-SND-633
fn link_runtime(block_size: usize) -> Result<Program, String> {
    use sharc_cc::driver;
    use sharc_ld::Input;
    let input = |name: &str, obj| Input {
        name: name.into(),
        obj,
    };
    let asm = |name: &str, text: &str| {
        let (o, d) = sharc_as::assemble_str(name, text, &sharc_as::Options::default());
        o.map(|o| input(name, o)).ok_or(d.errors.join("\n"))
    };
    let mut table = String::from(".section .data;\n");
    for n in dspx::import_names() {
        table += &format!("    .word {n};\n");
    }
    let prefix = if block_size == BLOCK {
        String::new()
    } else {
        format!("#define DSP_BLOCK {block_size}\n")
    };
    let rt = format!(
        "{prefix}{}",
        include_str!("../c/bench_rt.c").replace(
            "#include \"block.h\"",
            include_str!("../../soundpack/abi/block.h"),
        )
    );
    let ro = driver::runtime_opts();
    let rt = driver::to_asm(&rt, "bench_rt.c", &ro)?;
    let inputs = [
        asm("stub.s", STUB)?,
        asm("imports.s", &table)?,
        asm("bench_rt.s", &rt)?,
    ];
    let own = driver::runtime_objects(&ro)?;
    let own = own.into_iter().filter(|(n, _)| n != "crt0.o");
    let maths = driver::libm_objects()?.iter().cloned();
    let lazy: Vec<Input> = own.chain(maths).map(|(n, o)| input(&n, o)).collect();
    let mem = MemoryMap::parse(include_str!("../c/bench.mem")).map_err(|e| format!("{e:?}"))?;
    let out = sharc_ld::link_lazy((&inputs, &lazy), &mem, &sharc_ld::Options::default())
        .map_err(|e| e.to_string())?;
    Ok(Program { exe: out.exe })
}

/// A module loaded into the simulator.
#[derive(Debug)]
pub struct Runner {
    name: String,
    dsp: Dsp,
    state: u32,
    n_in: usize,
    n_out: usize,
    block_size: usize,
    param: bool,
    event: bool,
    reset: bool,
    has_idle: bool,
    /// Cycles of everything called since [`Runner::take_cycles`].
    cycles: u64,
    /// Most cycles of a call of idle, which are not among those.
    pub idle_max: u32,
    pub mbpm: u32,
}

const FUNCS: [(&str, u32); 6] = [
    ("__m_init", 6),
    ("__m_param", 7),
    ("__m_process", 8),
    ("__m_event", 9),
    ("__m_reset", 10),
    ("__m_idle", 11),
];

impl Runner {
    /// Loads and initialises the module; parameters have their defaults. Of a whole-unit module it is
    /// the part for DSP 1.
    // TRLC-LINKS: REQ-SND-633
    pub fn new(m: &Module) -> Result<Runner, String> {
        Runner::part(m, &m.image)
    }

    /// As [`Runner::new`], for one of the images of the module.
    // TRLC-LINKS: REQ-SND-633, REQ-SND-076
    pub fn part(m: &Module, i: &Image) -> Result<Runner, String> {
        Runner::refusing(m, i, 0)
    }

    /// As [`Runner::part`], but the engine refuses the request `refuse` for external memory (from 1;
    /// 0: none).
    // TRLC-LINKS: REQ-SND-130
    pub fn refusing(m: &Module, i: &Image, refuse: u32) -> Result<Runner, String> {
        let block_size = m.block_size() as usize;
        let prog = runtime(block_size)?;
        let mut dsp = Dsp::new(&prog)?;
        dsp.limit = limits::RETURN_CYCLES.into();
        let mut r = Runner {
            name: m.meta.get("name").unwrap_or("The sound").into(),
            dsp,
            state: INT,
            n_in: i.n_in as usize,
            n_out: i.n_out as usize,
            block_size,
            param: false,
            event: false,
            reset: false,
            has_idle: false,
            cycles: 0,
            idle_max: 0,
            mbpm: MBPM,
        };
        r.place(i)?;
        r.dsp.write_u32(INT, &vec![0; i.state_int as usize]);
        let sets = [
            ("_rt_ext", EXT.0),
            ("_rt_ext_end", EXT.1),
            ("_rt_refuse", refuse),
        ];
        for (n, v) in sets {
            let a = r.dsp.sym(n);
            r.dsp.write_u32(a, &[v]);
        }
        r.dsp.call("_rt_tick", &[MBPM])?;
        let state = r.state;
        let good = r.called("init", &[state])?.1 != 0;
        r.state_is_all()?;
        if !good {
            return Err("init failed: not enough memory".into());
        }
        for (k, p) in m.params.iter().enumerate() {
            r.param(k, p.default)?;
        }
        r.settle()?;
        r.cycles = 0;
        Ok(r)
    }

    /// The size in the file names the internal memory of a sound, and unit and studio go by it: a sound that
    /// asks for more has no true size.
    // TRLC-LINKS: REQ-SND-436
    pub fn state_is_all(&mut self) -> Result<(), String> {
        match self.word("_rt_inner") {
            0 => Ok(()),
            words => Err(format!(
                "the module takes {words} words of internal memory with mem_alloc, which its size does not show: put them into its state (state_size), or take MEM_EXT"
            )),
        }
    }

    /// Loads code and data at their addresses and names the class's functions.
    // TRLC-LINKS: REQ-SND-633
    fn place(&mut self, i: &Image) -> Result<(), String> {
        let names: Vec<&str> = dspx::import_names().collect();
        let at = |k: u32| self.dsp.prog.sym(names.get(k as usize)?);
        let (code, data) = i
            .relocate(CODE_AT, DATA_AT, &at)
            .map_err(|e| e.to_string())?;
        let load = self.dsp.s.load_pm48(CODE_AT, &code);
        load.map_err(|e| format!("{e:?}"))?;
        self.dsp.write_u32(DATA_AT, &data);
        for (name, field) in FUNCS {
            let addr = data[(i.class_off + field) as usize];
            if addr == 0 {
                continue;
            }
            let exe = &mut self.dsp.prog.exe;
            exe.symbols.push(sharc_obj::Symbol {
                name: name.into(),
                value: addr,
                section: sharc_obj::SymSection::Abs,
                bind: sharc_obj::Bind::Global,
                kind: sharc_obj::SymKind::Func,
                size: 0,
            });
        }
        let has = |n: &str| self.dsp.prog.sym(n).is_some();
        (self.param, self.event) = (has("__m_param"), has("__m_event"));
        (self.reset, self.has_idle) = (has("__m_reset"), has("__m_idle"));
        Ok(())
    }

    // TRLC-LINKS: REQ-SND-633
    fn call(&mut self, f: &str, args: &[u32]) -> Result<(), String> {
        self.cycles += self.called(f, args)?.0;
        Ok(())
    }

    /// Calls the function `f` of the module; its cycles with those of the engine's services that it
    /// used, and its result.
    // TRLC-LINKS: REQ-SND-088, REQ-SND-090, REQ-SND-633
    fn called(&mut self, f: &str, args: &[u32]) -> Result<(u64, u32), String> {
        let symbol = format!("__m_{f}");
        let before = self.word("_rt_services");
        let result = self.dsp.call_ret(&symbol, args);
        let services = self.word("_rt_services").wrapping_sub(before);
        let result = result.map(|(cycles, value)| (cycles + u64::from(services), value));
        result.map_err(|e| match e.contains(NO_RETURN) {
            true => format!(
                "{} never ends: its {f} takes more than {} cycles, a tenth of a second",
                self.name,
                limits::RETURN_CYCLES
            ),
            false => e.replace("__m_", ""),
        })
    }

    /// Every item that an impulse-response parameter names from now on is a decaying response of
    /// `samples`.
    // TRLC-LINKS: REQ-SND-071
    pub fn load_response(&mut self, samples: u32) {
        let sample = |k: u32| {
            (-(k as f32) * 6.0 / samples as f32).exp()
                * if k.is_multiple_of(3) { 0.5 } else { -0.2 }
        };
        let response: Vec<f32> = (0..samples).map(sample).collect();
        self.dsp.write_f32(RESPONSE, &response);
        for (name, value) in [("_rt_response", RESPONSE), ("_rt_response_words", samples)] {
            let at = self.dsp.sym(name);
            self.dsp.write_u32(at, &[value]);
        }
    }

    /// Cycles since the last call of this function.
    // TRLC-LINKS: REQ-SND-620
    pub fn take_cycles(&mut self) -> u64 {
        std::mem::take(&mut self.cycles)
    }

    // TRLC-LINKS: REQ-SND-633
    pub fn param(&mut self, k: usize, v: f32) -> Result<(), String> {
        let state = self.state;
        if self.param {
            // (state, index, value)
            self.call("param", &[state, k as u32, v.to_bits()])?;
        }
        Ok(())
    }

    // TRLC-LINKS: REQ-SND-633
    pub fn event(&mut self, kind: u32, a: &[u32]) -> Result<(), String> {
        if self.event {
            self.dsp.write_u32(IO_AT, a);
            let args = [self.state, kind, IO_AT, a.len() as u32];
            self.call("event", &args)?;
        }
        Ok(())
    }

    // TRLC-LINKS: REQ-SND-633
    pub fn act(&mut self, a: &Action) -> Result<(), String> {
        match a {
            Action::Param(k, v) => self.param(*k, *v),
            Action::Event(kind, a) => self.event(*kind, a),
            Action::Reset => self.reset(),
        }
    }

    /// The work outside the audio path, until none is left.
    // TRLC-LINKS: REQ-SND-633
    pub fn settle(&mut self) -> Result<(), String> {
        for _ in 0..100_000 {
            if !self.idle()? {
                return Ok(());
            }
        }
        Err("idle never finishes".into())
    }

    /// One call of the work outside the audio path; whether some is left.
    // TRLC-LINKS: REQ-SND-633, REQ-SND-079
    fn idle(&mut self) -> Result<bool, String> {
        if !self.has_idle {
            return Ok(false);
        }
        let (cycles, left) = self.called("idle", &[self.state])?;
        let cycles = u32::try_from(cycles).unwrap_or(u32::MAX);
        self.idle_max = self.idle_max.max(cycles);
        Ok(left != 0)
    }

    // TRLC-LINKS: REQ-SND-633
    pub fn reset(&mut self) -> Result<(), String> {
        let state = self.state;
        if self.reset {
            self.called("reset", &[state])?;
        }
        self.settle()
    }

    /// Block size in samples configured for this runner (16 or 32).
    // TRLC-LINKS: REQ-SND-633
    pub fn block_size(&self) -> usize {
        self.block_size
    }

    /// One block of `self.block_size()` samples and the call of `idle` after it.
    // TRLC-LINKS: REQ-SND-633
    pub fn process_n(&mut self, input: &[&[f32]]) -> Result<Vec<Vec<f32>>, String> {
        let bs = self.block_size;
        let mbpm = self.mbpm;
        self.dsp.call("_rt_tick", &[mbpm])?;
        let buf = |k: usize| IO_AT + 32 + (k * bs) as u32;
        let ptr = IO_AT + 16;
        let ptrs: Vec<u32> = (0..8).map(buf).collect();
        self.dsp.write_u32(ptr, &ptrs);
        let silence = vec![0.0; bs];
        for k in 0..self.n_in {
            let ch = input.get(k).copied().unwrap_or(&silence);
            self.dsp.write_f32(buf(k), &ch[..bs]);
        }
        let args = [self.state, ptr, ptr + 4, bs as u32];
        self.call("process", &args)?;
        self.idle()?;
        Ok((0..self.n_out)
            .map(|k| self.dsp.read_f32(buf(4 + k), bs))
            .collect())
    }

    /// One block and the call of `idle` that the engine makes after it; `input` has [`BLOCK`] samples per
    /// input channel.
    // TRLC-LINKS: REQ-SND-633
    pub fn process(&mut self, input: &[[f32; BLOCK]]) -> Result<Vec<[f32; BLOCK]>, String> {
        let slices: Vec<&[f32]> = input.iter().map(|c| &c[..]).collect();
        let out = self.process_n(&slices)?;
        Ok(out
            .into_iter()
            .map(|v| {
                let mut o = [0.0; BLOCK];
                o.copy_from_slice(&v[..BLOCK]);
                o
            })
            .collect())
    }

    // TRLC-LINKS: REQ-SND-633
    fn word(&mut self, sym: &str) -> u32 {
        let a = self.dsp.sym(sym);
        self.dsp.read_u32(a, 1)[0]
    }

    // TRLC-LINKS: REQ-SND-618
    pub fn meters(&mut self) -> Vec<f32> {
        let a = self.dsp.sym("_rt_meter");
        self.dsp.read_f32(a, 4)
    }

    /// Events sent so far, and the last one (kind, count, operands).
    // TRLC-LINKS: REQ-SND-626
    pub fn events(&mut self) -> (u32, Vec<u32>) {
        let n = self.word("_rt_events");
        let a = self.dsp.sym("_rt_event");
        (n, self.dsp.read_u32(a, 6))
    }

    /// External words in use.
    // TRLC-LINKS: REQ-SND-633
    pub fn external(&mut self) -> u32 {
        self.word("_rt_ext") - EXT.0
    }
}

/// What to do before a block of [`render`].
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Param(usize, f32),
    Event(u32, Vec<u32>),
    Reset,
}

/// A performance: the input channels, the length and the actions (block, what) in order.
#[derive(Debug, Clone, Default)]
pub struct Take {
    pub input: Vec<Vec<f32>>,
    pub blocks: usize,
    pub actions: Vec<(usize, Action)>,
}

impl Take {
    // TRLC-LINKS: REQ-SND-633
    fn input_block_n(&self, b: usize, block_size: usize) -> Vec<Vec<f32>> {
        let sample = |c: &[f32], i: usize| c.get(b * block_size + i).copied().unwrap_or(0.0);
        let channels = self.input.iter();
        channels
            .map(|c| (0..block_size).map(|i| sample(c, i)).collect())
            .collect()
    }
}

/// The output channels of a module that plays `take`. In a whole-unit module the second part plays on
/// the outputs of the first, without the delay of the link between the DSPs.
// TRLC-LINKS: REQ-SND-633, REQ-SND-076
pub fn render(m: &Module, take: &Take) -> Result<Vec<Vec<f32>>, String> {
    let bs = m.block_size() as usize;
    let parts = m.parts().map(|i| Runner::part(m, i));
    let mut parts = parts.collect::<Result<Vec<_>, _>>()?;
    let n_out = parts.last().map_or(0, |r| r.n_out);
    let mut out = vec![Vec::with_capacity(take.blocks * bs); n_out];
    let mut next = take.actions.iter().peekable();
    for b in 0..take.blocks {
        while let Some((_, a)) = next.next_if(|(at, _)| *at <= b) {
            parts.iter_mut().try_for_each(|r| r.act(a))?;
        }
        let input = take.input_block_n(b, bs);
        let y = parts.iter_mut().try_fold(input, |x, r| {
            let refs: Vec<&[f32]> = x.iter().map(Vec::as_slice).collect();
            r.process_n(&refs)
        })?;
        out.iter_mut().zip(y).for_each(|(o, y)| o.extend(y));
    }
    Ok(out)
}
