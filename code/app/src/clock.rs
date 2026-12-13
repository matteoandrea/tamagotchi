//! O relógio que a lógica recebe de fora (nada aqui lê a hora sozinho: fica testável).

use std::time::{Duration, Instant, SystemTime};

/// `now` mede intervalos (decaimento, gestos); `wall` é a hora do calendário (mensagens, disco).
#[derive(Clone, Copy, Debug)]
pub struct Clock {
    pub now: Instant,
    pub wall: SystemTime,
}

impl Clock {
    pub fn real() -> Self {
        Self { now: Instant::now(), wall: SystemTime::now() }
    }

    /// O mesmo relógio, `d` depois.
    pub fn plus(self, d: Duration) -> Self {
        Self { now: self.now + d, wall: self.wall + d }
    }

    pub fn plus_ms(self, ms: u64) -> Self {
        self.plus(Duration::from_millis(ms))
    }
}
