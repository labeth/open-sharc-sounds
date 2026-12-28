// ENGMODEL-OWNER-UNIT: FU-SND-CONV
// TRLC-LINKS: REQ-SND-332
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match soundconv::cli::run(&args) {
        Ok(s) => print!("{s}"),
        Err(e) => {
            eprintln!("soundconv: {e}");
            std::process::exit(1);
        }
    }
}
