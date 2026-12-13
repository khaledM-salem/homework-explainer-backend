use std::{
    collections::{HashMap, VecDeque},
    net::IpAddr,
    sync::Arc,
    time::{Duration, Instant},
};

use tokio::sync::Mutex;

const MAX_REQUESTS_PER_WINDOW: usize = 200;
const WINDOW: Duration = Duration::from_secs(60);

#[derive(Clone, Default)]
pub struct RateLimiter {
    requests: Arc<Mutex<HashMap<IpAddr, VecDeque<Instant>>>>,
}

impl RateLimiter {
    pub async fn check(&self, ip: IpAddr) -> bool {
        let now = Instant::now();
        let window_start = now - WINDOW;
        let mut requests = self.requests.lock().await;
        let entries = requests.entry(ip).or_default();

        while entries
            .front()
            .is_some_and(|timestamp| *timestamp < window_start)
        {
            entries.pop_front();
        }

        if entries.len() >= MAX_REQUESTS_PER_WINDOW {
            return false;
        }

        entries.push_back(now);
        true
    }
}
