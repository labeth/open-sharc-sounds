// ENGMODEL-OWNER-UNIT: FU-SND-SOUNDC
//! The arguments of a command.

use std::path::PathBuf;

/// Options with their values, flags, and the files (at least one).
pub struct Args {
    options: Vec<(String, String)>,
    flags: Vec<String>,
    pub files: Vec<PathBuf>,
}

impl Args {
    /// `valued`: the options that take a value; `flags`: those that do not.
    // TRLC-LINKS: REQ-SND-632
    pub fn parse(args: &[String], valued: &[&str], flags: &[&str]) -> Result<Args, String> {
        let mut a = Args {
            options: Vec::new(),
            flags: Vec::new(),
            files: Vec::new(),
        };
        let mut it = args.iter();
        while let Some(x) = it.next() {
            if valued.contains(&x.as_str()) {
                let v = it.next().ok_or(format!("{x} needs a value"))?;
                a.options.push((x.clone(), v.clone()));
            } else if flags.contains(&x.as_str()) {
                a.flags.push(x.clone());
            } else if x.starts_with('-') {
                return Err(format!("unknown option {x}; soundc help lists them"));
            } else {
                a.files.push(x.into());
            }
        }
        if a.files.is_empty() {
            return Err("a file is missing; soundc help shows the commands".into());
        }
        Ok(a)
    }

    /// The value of an option, the last if it is given again.
    // TRLC-LINKS: REQ-SND-632
    pub fn get(&self, k: &str) -> Option<&str> {
        let mut o = self.options.iter().rev();
        o.find(|(n, _)| n == k).map(|(_, v)| v.as_str())
    }

    // TRLC-LINKS: REQ-SND-632
    pub fn all<'a>(&'a self, k: &'a str) -> impl Iterator<Item = &'a str> {
        let o = self.options.iter().filter(move |(n, _)| n == k);
        o.map(|(_, v)| v.as_str())
    }

    // TRLC-LINKS: REQ-SND-632
    pub fn has(&self, k: &str) -> bool {
        self.flags.iter().any(|f| f == k)
    }

    /// A number given as an option.
    // TRLC-LINKS: REQ-SND-632
    pub fn number(&self, k: &str, default: f32) -> Result<f32, String> {
        self.get(k).map_or(Ok(default), number)
    }
}

// TRLC-LINKS: REQ-SND-632
pub fn number(s: &str) -> Result<f32, String> {
    s.parse().map_err(|_| format!("{s}: not a number"))
}
