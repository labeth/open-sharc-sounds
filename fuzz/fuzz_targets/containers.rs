// ENGMODEL-OWNER-UNIT: FU-SND-PACK
//! Sound containers from outside (.ohm models, .ohi IRs, .ohp packs, .ohk kits, .ohw wavetables,
//! .ohb preset banks, .ohx sound modules): every reader reports errors, never panics; a container that reads back
//! re-serialises to one that reads again, with the same bytes.
#![no_main]
use libfuzzer_sys::fuzz_target;
use soundpack::container::Container;
use soundpack::licence::Provenance;
use soundpack::meta::Meta;
use soundpack::pack::Pack;

macro_rules! round_trip {
    ($ty:ty, $data:expr) => {
        if let Ok(x) = <$ty>::from_bytes($data) {
            if let Ok(b) = x.to_bytes() {
                let y = <$ty>::from_bytes(&b).expect("a re-serialised container reads back");
                assert_eq!(y.to_bytes().ok(), Some(b), "serialisation is stable");
            }
        }
    };
}

fuzz_target!(|data: &[u8]| {
    let _ = Container::parse(data);
    let _ = Pack::parse(data);
    let _ = Meta::decode(data);
    let _ = Provenance::decode(data);
    round_trip!(soundpack::model::Model, data);
    round_trip!(soundpack::ir::Ir, data);
    round_trip!(soundpack::kit::Kit, data);
    round_trip!(soundpack::wavetable::Wavetable, data);
    round_trip!(soundpack::presetbank::PresetBank, data);
    round_trip!(soundpack::Module, data);
});
