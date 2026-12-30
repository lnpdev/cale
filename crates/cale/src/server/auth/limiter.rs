use std::{
    collections::HashMap,
    net::{IpAddr, Ipv6Addr},
    sync::Mutex,
    time::{Duration, Instant},
};

const MAX_ATTEMPTS: u32 = 5;
const WINDOW: Duration = Duration::from_secs(60);

struct Attempts {
    count: u32,
    since: Instant,
}

/// Limits login attempts per client address.
#[derive(Default)]
pub struct LoginLimiter {
    attempts: Mutex<HashMap<IpAddr, Attempts>>,
}

impl LoginLimiter {
    /// Counts the attempt before the password is checked, so parallel requests cannot bypass it.
    pub fn try_acquire(&self, ip: IpAddr) -> bool {
        let mut attempts = self.attempts.lock().unwrap();
        attempts.retain(|_, entry| entry.since.elapsed() < WINDOW);

        let entry = attempts.entry(client_key(ip)).or_insert(Attempts {
            count: 0,
            since: Instant::now(),
        });
        if entry.count >= MAX_ATTEMPTS {
            return false;
        }
        entry.count += 1;
        true
    }

    pub fn reset(&self, ip: IpAddr) {
        self.attempts.lock().unwrap().remove(&client_key(ip));
    }
}

/// An IPv6 client usually owns a whole /64, so it is counted as one address.
fn client_key(ip: IpAddr) -> IpAddr {
    match ip.to_canonical() {
        IpAddr::V6(ip) => Ipv6Addr::from_bits(ip.to_bits() & (u128::MAX << 64)).into(),
        ip => ip,
    }
}
