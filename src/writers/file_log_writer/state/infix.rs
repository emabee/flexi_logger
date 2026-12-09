use super::zdt_from_infix;

// The format for timestamps that is used in the infix.
#[derive(Clone, Debug)]
pub(crate) enum InfixTimestampFormat {
    Std,
    Custom(String),
}
impl InfixTimestampFormat {
    pub(super) fn custom(fmt: &str) -> Self {
        Self::Custom(String::from(fmt))
    }
    pub(crate) fn format(&self) -> &str {
        match self {
            Self::Std => "r%Y-%m-%d_%H-%M-%S",
            Self::Custom(fmt) => fmt,
        }
    }
}

// Verifies if an indix conforms to a filter.
#[derive(Clone)]
pub(crate) enum InfixFilter {
    Timestamps(InfixTimestampFormat),
    Numbers,
    Equals(String),
    None,
    #[cfg(test)]
    StartsWith(String),
}
impl InfixFilter {
    //
    pub(crate) fn accepts(&self, infix: &str) -> bool {
        match self {
            InfixFilter::Timestamps(infix_format) => zdt_from_infix(infix, infix_format).is_ok(),
            InfixFilter::Numbers => {
                if infix.len() > 2 {
                    let mut chars = infix.chars();
                    chars.next().unwrap() == 'r' && chars.all(|c| c.is_ascii_digit())
                } else {
                    false
                }
            }
            InfixFilter::Equals(s) => infix.eq(s),
            InfixFilter::None => false,
            #[cfg(test)]
            InfixFilter::StartsWith(s) => infix.starts_with(s),
        }
    }
}

#[cfg(test)]
mod test {
    use super::{InfixFilter, InfixTimestampFormat};

    #[test]
    fn test_accepts() {
        assert!(InfixFilter::Timestamps(InfixTimestampFormat::Std).accepts("r2026-10-12_01-02-03"));
        assert!(!InfixFilter::Timestamps(InfixTimestampFormat::Std).accepts("r2026-10-12 01-02-03"));

        assert!(InfixFilter::Numbers.accepts("r12321"));
        assert!(!InfixFilter::Numbers.accepts("r2026-10-12_01-02-03"));
        // Equls(String),
        assert!(InfixFilter::Equals("rabe".to_string()).accepts("rabe"));
        assert!(!InfixFilter::Equals("rabe".to_string()).accepts("abe"));
        // None,
        assert!(!InfixFilter::None.accepts(""));
    }
}
