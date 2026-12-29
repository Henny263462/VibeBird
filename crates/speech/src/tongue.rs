#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tongue {
    German,
    English,
    French,
    Spanish,
    Italian,
    Polish,
    Turkish,
}

impl Tongue {
    pub const ALL: [Self; 7] = [Self::German, Self::English, Self::French, Self::Spanish, Self::Italian, Self::Polish, Self::Turkish];

    pub fn code(self) -> &'static str {
        match self {
            Self::German => "de",
            Self::English => "en",
            Self::French => "fr",
            Self::Spanish => "es",
            Self::Italian => "it",
            Self::Polish => "pl",
            Self::Turkish => "tr",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::German => "Deutsch",
            Self::English => "English",
            Self::French => "Français",
            Self::Spanish => "Español",
            Self::Italian => "Italiano",
            Self::Polish => "Polski",
            Self::Turkish => "Türkçe",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        let start = code.split(['-', '_', '.']).next()?.to_lowercase();
        Self::ALL.into_iter().find(|tongue| tongue.code() == start)
    }
}
