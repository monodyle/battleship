use std::collections::BTreeMap;
use std::str::FromStr;

/// Options of the form `--name value` or `--flag`.
#[derive(Debug, Default)]
pub struct Args {
    options: BTreeMap<String, Option<String>>,
}

impl Args {
    pub fn parse(raw: &[String]) -> Result<Args, String> {
        let mut options = BTreeMap::new();
        let mut i = 0;
        while i < raw.len() {
            let Some(name) = raw[i].strip_prefix("--") else {
                return Err(format!("expected an option, found {:?}", raw[i]));
            };
            let value = raw.get(i + 1).filter(|v| !v.starts_with("--")).cloned();
            i += if value.is_some() { 2 } else { 1 };
            if options.insert(name.to_string(), value).is_some() {
                return Err(format!("--{name} is given twice"));
            }
        }
        Ok(Args { options })
    }

    /// Takes the value of an option, or the default when it is absent.
    pub fn take<T: FromStr>(&mut self, name: &str, default: T) -> Result<T, String> {
        match self.options.remove(name) {
            None => Ok(default),
            Some(None) => Err(format!("--{name} needs a value")),
            Some(Some(v)) => v.parse().map_err(|_| format!("--{name}: cannot read {v:?}")),
        }
    }

    /// Takes the text of an option, if present.
    pub fn take_text(&mut self, name: &str) -> Result<Option<String>, String> {
        match self.options.remove(name) {
            None => Ok(None),
            Some(None) => Err(format!("--{name} needs a value")),
            Some(Some(v)) => Ok(Some(v)),
        }
    }

    /// Takes a flag without a value.
    pub fn take_flag(&mut self, name: &str) -> Result<bool, String> {
        match self.options.remove(name) {
            None => Ok(false),
            Some(None) => Ok(true),
            Some(Some(v)) => Err(format!("--{name} takes no value, found {v:?}")),
        }
    }

    /// Fails if an option was not used by the command.
    pub fn finish(self) -> Result<(), String> {
        match self.options.keys().next() {
            None => Ok(()),
            Some(name) => Err(format!("unknown option --{name}")),
        }
    }
}
