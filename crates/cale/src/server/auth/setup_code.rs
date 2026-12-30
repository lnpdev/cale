use std::{
    sync::Mutex,
    time::{Duration, Instant},
};

use super::session;

/// Printing is triggered by a public route, this keeps it from flooding the logs.
const PRINT_INTERVAL: Duration = Duration::from_secs(60);

struct Issued {
    code: String,
    printed_at: Instant,
}

/// Proves that whoever creates an account can read the server logs.
#[derive(Default)]
pub struct SetupCode {
    issued: Mutex<Option<Issued>>,
}

impl SetupCode {
    /// Generates a code if there is none. It then stays the same until an account is created.
    pub fn print(&self) -> anyhow::Result<()> {
        let mut issued = self.issued.lock().unwrap();

        let code = match issued.as_ref() {
            Some(current) if current.printed_at.elapsed() < PRINT_INTERVAL => return Ok(()),
            Some(current) => current.code.clone(),
            None => session::random_hex::<8>()?,
        };

        tracing::warn!("setup code to create an account: {code}");
        *issued = Some(Issued {
            code,
            printed_at: Instant::now(),
        });
        Ok(())
    }

    /// Always false until the code has been printed.
    pub fn matches(&self, code: &str) -> bool {
        let issued = self.issued.lock().unwrap();
        // Comparing hashes keeps the timing independent from the code itself.
        issued
            .as_ref()
            .is_some_and(|issued| session::hash_token(&issued.code) == session::hash_token(code))
    }

    /// Called once an account is created, so a code only works once.
    pub fn clear(&self) {
        *self.issued.lock().unwrap() = None;
    }
}
