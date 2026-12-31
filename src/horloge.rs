//! Horloge : celle du système, ou celle de la page quand le moteur tourne dans un navigateur.

#[cfg(not(target_arch = "wasm32"))]
pub use std::time::Instant;

#[cfg(not(target_arch = "wasm32"))]
pub fn maintenant() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

#[cfg(target_arch = "wasm32")]
mod page {
    #[link(wasm_import_module = "page")]
    extern "C" {
        /// Millisecondes depuis 1970
        fn horloge() -> f64;
    }
    fn ms() -> f64 {
        unsafe { horloge() }
    }
    #[derive(Clone, Copy)]
    pub struct Instant(f64);
    impl Instant {
        pub fn now() -> Self {
            Self(ms())
        }
        pub fn elapsed(&self) -> std::time::Duration {
            std::time::Duration::from_secs_f64(((ms() - self.0) / 1000.0).max(0.0))
        }
    }
    pub fn maintenant() -> i64 {
        (ms() / 1000.0) as i64
    }
}
#[cfg(target_arch = "wasm32")]
pub use page::*;
