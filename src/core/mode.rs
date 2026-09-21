#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineMode {
    Debug,
    Release,
}

impl Default for EngineMode {
    fn default() -> Self {
        if cfg!(debug_assertions) {
            Self::Debug
        } else {
            Self::Release
        }
    }
}

impl EngineMode {
    #[inline]
    pub fn is_debug(&self) -> bool {
        matches!(self, Self::Debug)
    }

    #[inline]
    pub fn is_release(&self) -> bool {
        matches!(self, Self::Release)
    }

    #[inline]
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Debug => "debug",
            Self::Release => "release",
        }
    }
}
