use crate::error::{Error, Result};

/// `{major}[.{minor}[.{patch}[.{build}]]]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
    pub build: u32,
}

impl Version {
    pub fn parse(value: &str) -> Result<Self> {
        let parts: Vec<&str> = value.split('.').collect();
        let numbers: Option<Vec<u32>> = parts.iter().map(|p| p.parse().ok()).collect();
        match numbers {
            Some(n) if (1..=4).contains(&n.len()) => {
                let at = |i| n.get(i).copied().unwrap_or(0);
                Ok(Version { major: at(0), minor: at(1), patch: at(2), build: at(3) })
            }
            _ => Err(Error::msg(format!("Invalid format; expected \"{{major}}[.{{minor}}[.{{patch}}[.{{build}}]]]\" but was \"{value}\""))),
        }
    }

    /// Compared as Elgato's SDK does: major, minor, build, then patch.
    pub(crate) fn key(&self) -> (u32, u32, u32, u32) {
        (self.major, self.minor, self.build, self.patch)
    }
}
