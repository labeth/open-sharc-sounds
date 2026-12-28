// ENGMODEL-OWNER-UNIT: FU-SND-BENCH
//! The ADSP-21469 on-chip peripherals (`adsp2146x` crate of open-helixlt-sim) as the core's
//! bus, so kernels can use the FIR/IIR/FFT accelerators (HWR ch. 7) and DMA with the timing
//! the peripheral model gives. No pins or peers are attached: audio, SPI and link ports are
//! idle.

use adsp2146x::{Adsp2146x, CoreLink, DmaWidth};
use sharc::{CoreSide, ExtAccess, SharcBus, Width};
use sim_core::Ps;

// TRLC-LINKS: REQ-SND-020
fn width(w: DmaWidth) -> Width {
    match w {
        DmaWidth::W16 => Width::W16,
        DmaWidth::W32 => Width::W32,
        DmaWidth::W48 => Width::W48,
        DmaWidth::W64 => Width::W64,
    }
}

struct Link<'a> {
    side: &'a mut CoreSide,
}

impl CoreLink for Link<'_> {
    // TRLC-LINKS: REQ-SND-020
    fn now(&self) -> Ps {
        self.side.now()
    }
    // TRLC-LINKS: REQ-SND-020
    fn dma_read(&mut self, addr: u32, w: DmaWidth) -> Option<u64> {
        self.side.dma_read(addr, width(w))
    }
    // TRLC-LINKS: REQ-SND-020
    fn dma_write(&mut self, addr: u32, w: DmaWidth, v: u64) -> bool {
        self.side.dma_write(addr, width(w), v)
    }
    // TRLC-LINKS: REQ-SND-020
    fn irq_line(&mut self, p: u8, level: bool) {
        self.side.irq_line(p, level)
    }
    // TRLC-LINKS: REQ-SND-020
    fn irq_latch(&mut self, p: u8) {
        self.side.irq_latch(p)
    }
    // TRLC-LINKS: REQ-SND-020
    fn irq_pin(&mut self, irq: u8, level: bool) {
        self.side.irq_pin(irq, level)
    }
    // TRLC-LINKS: REQ-SND-020
    fn sysctl(&self) -> u32 {
        self.side.sysctl
    }
    // TRLC-LINKS: REQ-SND-020
    fn clock_changed(&mut self, cclk_hz: u64) {
        self.side.clock_changed(cclk_hz)
    }
    // TRLC-LINKS: REQ-SND-020
    fn boot_idle(&mut self) {
        self.side.boot_idle()
    }
    // TRLC-LINKS: REQ-SND-020
    fn sperri(&mut self, level: bool) {
        self.side.sperri(level)
    }
}

/// The peripheral block behind the core's I/O processor space.
pub struct PerBus {
    pub per: Adsp2146x,
}

impl std::fmt::Debug for PerBus {
    // TRLC-LINKS: REQ-SND-400
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PerBus").finish_non_exhaustive()
    }
}

impl PerBus {
    // TRLC-LINKS: REQ-SND-400
    pub fn new(side: &mut CoreSide) -> PerBus {
        // BOOT_CFG 011: no boot (data sheet table 8); the harness loads memory directly.
        let mut per = Adsp2146x::new(adsp2146x::Config {
            boot_cfg: 3,
            ..Default::default()
        });
        per.reset(adsp2146x::ResetKind::PowerOn, &mut Link { side });
        PerBus { per }
    }
}

impl SharcBus for PerBus {
    // TRLC-LINKS: REQ-SND-020
    fn iop_read(&mut self, addr: u32, side: &mut CoreSide) -> u32 {
        self.per.iop_read(addr, &mut Link { side })
    }
    // TRLC-LINKS: REQ-SND-020
    fn iop_write(&mut self, addr: u32, v: u32, side: &mut CoreSide) {
        self.per.iop_write(addr, v, &mut Link { side })
    }
    // TRLC-LINKS: REQ-SND-020
    fn iop_stall(&mut self, addr: u32, write: bool) -> bool {
        self.per.iop_stall(addr, write)
    }
    // TRLC-LINKS: REQ-SND-020
    fn next_event(&mut self) -> Option<Ps> {
        self.per.next_event()
    }
    // TRLC-LINKS: REQ-SND-020
    fn run_until(&mut self, t: Ps, side: &mut CoreSide) {
        self.per.run_until(t, &mut Link { side })
    }
    // TRLC-LINKS: REQ-SND-020
    fn ext_wait(&mut self, acc: sharc::ExtTiming, side: &mut CoreSide) -> Ps {
        let sharc::ExtTiming { addr, k, at, .. } = acc;
        let kind = match k {
            ExtAccess::Read => adsp2146x::ExtKind::Read,
            ExtAccess::Write => adsp2146x::ExtKind::Write,
            ExtAccess::Fetch => adsp2146x::ExtKind::Fetch,
        };
        self.per.ext_core_time((addr, kind), at, &mut Link { side })
    }
    // TRLC-LINKS: REQ-SND-020
    fn block_conflict(&mut self, addr: u32, at: Ps) -> bool {
        self.per.core_block_conflict(addr, at)
    }
    /// Without it the core's fast tiers would run on beside a DMA and never ask `block_conflict`.
    // TRLC-LINKS: REQ-SND-020
    fn internal_dma_from(&mut self, now: Ps) -> Option<Ps> {
        self.per.internal_dma_from(now)
    }
}

impl PerBus {
    /// Writes a peripheral register (IOP address) from the bench.
    // TRLC-LINKS: REQ-SND-400
    pub fn write_reg(&mut self, addr: u32, v: u32, side: &mut CoreSide) {
        self.per.iop_write(addr, v, &mut Link { side });
    }
    // TRLC-LINKS: REQ-SND-400
    pub fn read_reg(&mut self, addr: u32, side: &mut CoreSide) -> u32 {
        self.per.iop_read(addr, &mut Link { side })
    }
}
