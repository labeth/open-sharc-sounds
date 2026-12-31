# Open questions

## soundpack

- SP-1 Item signatures: packs carry SHA-256 integrity, not authenticity. Whether the unit should
  verify a signature (and whose key) is open; nothing in v1 reserves for it except new chunks.
- SP-2 GRU: the reference and the DSP generator (`sound_dsp::gru`) exist; soundconv still marks GRU
  models "reference only".
- SP-3 Quantised dtypes stay in the format for storage only: the kernels are f32 only
  (no packed integer SIMD MAC on the SHARC; layer histories, not weights, dominate memory); the
  loader expands Q forms to f32. soundconv quantises only on explicit request.
- SP-4 Models trained at 44.1 kHz: soundconv records the rate and warns; open is whether the unit chooses at run
  time between running as is (≈8.8 % frequency shift) or resampling around the model (hardware
  ASRC or a software SRC, whose cost is not measured).

## soundconv

- SC-1 `.nam` versions newer than 0.5.x are converted only when every key is understood; the
  newer WaveNet features (groups, bottleneck, FiLM, slimmable) are refused, not approximated.
- SC-2 AIDA-X conditioned models (in_shape 2 or 3): which preset controls feed the extra inputs,
  and their ranges, are not in the JSON.
- SC-3 Analytic budget assumes 450 MHz and 1 sustained MAC/cycle; replace with sound-bench numbers.
- SC-4 The default tail trim (-80 dB remaining energy) and the default energy normalisation are
  our choices; the IR length the DSP can afford per block stands in docs/budgets.md.

## studio

- ED-1 Interface/endpoint numbers belong to the device firmware (IF4, EP 0x05/0x85);
  hosts locate the interface by class triple FF/48/01. USB ids: pid.codes test id 1209:0001
  until a product id is registered.

## usb drive mode

- UD-1..UD-3: see docs/usb-drive.md §6 (uniformity-check duration, override after a failed
  check, confirmation that the original firmware never writes the gap).

## sound-ref / sound-dsp / sound-bench

- SR-1 CCLK: all % figures assume 450 MHz (CLKIN 25 MHz x 18 / 2; its origin is in docs/budgets.md). If CLKIN
  differs from 25 MHz on some units, they scale with 450 / f_CCLK.
- SR-2 RECIPS seed: the simulator's seed table is an approximation (the ROM is unpublished,
  sharc open question #recips). The DSP tanh uses two Newton steps, so the result does not
  depend on the seed beyond the last ulp; with one step it would.
- SR-4 The IIR and FFT accelerators are not used by the kernels here and have no simulated row in docs/budgets.md.
- SR-5 SIMD implicit access of a normal-word address: the kernels assume the PEy access goes
  to explicit + 1 for any (also odd) explicit address, as the simulator models it (FIR
  history pairs start at odd addresses). Hardware confirmation needed.
- SR-7 NUPOLS budgets assume the transforms of a large partition can be spread evenly over
  its period; the scheduler for that (or a lower-priority thread) is not implemented.

## A preview that starts without sound (open)

In a real browser with a real sound output, Play right after a new sound was opened (300 ms) gave the word "Playing"
and no level for five seconds: three of three starts of one page, and two of twelve of a later one, there without an
error in the console. In the 47 starts after that it did not come again. The cause is not known. The studio now
replaces an audio device whose engine does not report, also one that calls itself running. When nothing comes out for
four seconds it starts the sound again by itself, on a new device, and says so; when that is silent too it says "No sound.
Try again". That is not shown to be the mend for this case.

One way to such a silence is known since 27 December 2026 and mended: when every device of the browser needed more than two
seconds to begin, as on a busy computer, the studio gave up on each of two devices after two seconds, so that nothing
ever played. The second device now has ten seconds. Holding back the compiler alone did not lead to a silence.

A second way was seen on the same day in a browser test, with its record: both devices gave `error` twice within 40 ms and
stayed suspended, and the studio had only two tries. Devices that fail at once are now replaced for ten seconds.

One silent start in a test, without a real sound output, has such a record. The context was made and running, gave
`error` 15 ms later and was suspended; `resume()` was asked for, a second `error` came 43 ms later, and for 25 seconds the
time stood at 0 while the promise of `resume()` was neither kept nor broken. The console did name this error, which it
did not in two of the starts above. The studio waits two seconds for the engine's report and then takes a new device,
whatever becomes of that promise.

To explain the next one, record each `AudioContext` of the page from before its first script, by a subclass that notes
the time and the state at `new`, at each `statechange` and at each `error`, and read at the end:

| Record | What it means |
|---|---|
| `state`, `currentTime` | The time stands still at 0 or later: the device does not run, whatever its state says |
| `currentTime` goes on, no level | The device runs: a program that did not reach the engine, or a phrase that did not start |
| number of contexts | More than one: the studio has replaced a device |
| level every 0.7 s, before and after "Try again" | Whether a new device plays the same sound |

`e2e/trace.ts` in `open-sound-studio` keeps such a record in every browser test and prints it with a test that fails.
