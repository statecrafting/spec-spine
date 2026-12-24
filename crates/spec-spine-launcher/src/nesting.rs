// Spec: specs/233-a-launcher-reports-the-trust-it-had/spec.md
//! What stops a launcher from starting itself without end (spec 233 section
//! 3.3). A version question starts nothing further, and runs have a depth.

use std::ffi::OsStr;

use crate::failure::{Failure, Res};

/// Set for the version questions asked of a candidate, never for a run.
pub const PROBE: &str = "SPEC_SPINE_LAUNCHER_PROBE";
/// How many launches the engine is below.
pub const DEPTH: &str = "SPEC_SPINE_LAUNCH_DEPTH";
const LIMIT: u32 = 8;

/// Refuse a start that must go no further. Called before a repository is read;
/// the answer is the depth this launcher's own engine run carries.
pub fn admit() -> Res<u32> {
    next(
        std::env::var_os(PROBE).is_some(),
        std::env::var_os(DEPTH).as_deref(),
    )
}

fn next(probe: bool, received: Option<&OsStr>) -> Res<u32> {
    if probe {
        return Err(Failure::internal(format!(
            "{PROBE} is set: a launcher asked a candidate for its version and reached a launcher again"
        )));
    }
    let Some(v) = received else { return Ok(1) };
    let text = v.to_string_lossy();
    match text.parse::<u32>() {
        Ok(n) if n < LIMIT => Ok(n + 1),
        Ok(_) => Err(Failure::internal(format!(
            "{DEPTH} is {text}: a launcher runs below at most {} others",
            LIMIT - 1
        ))),
        Err(_) => Err(Failure::internal(format!(
            "{DEPTH} is {text:?}, which is not a depth"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_is_one_deeper_than_the_launch_it_is_below() {
        assert_eq!(next(false, None).unwrap(), 1);
        assert_eq!(next(false, Some(OsStr::new("1"))).unwrap(), 2);
        assert_eq!(next(false, Some(OsStr::new("7"))).unwrap(), 8);
    }

    #[test]
    fn eight_or_more_and_anything_that_is_no_number_are_refused() {
        for v in ["8", "9", "4294967296", "", "-1", "two"] {
            let f = next(false, Some(OsStr::new(v))).unwrap_err();
            assert_eq!(f.code, 4, "{v}");
            assert!(f.message.contains(DEPTH), "{v}: {}", f.message);
        }
    }

    #[test]
    fn a_question_is_refused_at_any_depth() {
        assert_eq!(next(true, None).unwrap_err().code, 4);
        assert_eq!(next(true, Some(OsStr::new("1"))).unwrap_err().code, 4);
    }
}
