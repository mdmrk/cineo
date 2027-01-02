use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};

const TICKS_WITHOUT_PEERS: u32 = 3;
const FIRST_RETRY_TICKS: u32 = 30;
const LAST_RETRY_TICKS: u32 = 300;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Sample {
    pub(crate) waiting: bool,
    pub(crate) fetched: u64,
    pub(crate) peers: u32,
}

#[derive(Debug)]
struct Stall {
    fetched: u64,
    fetched_since_restart: bool,
    quiet_ticks: u32,
    retry_ticks: u32,
}

impl Default for Stall {
    fn default() -> Self {
        Self {
            fetched: 0,
            fetched_since_restart: false,
            quiet_ticks: 0,
            retry_ticks: FIRST_RETRY_TICKS,
        }
    }
}

impl Stall {
    fn should_restart(&mut self, sample: Sample) -> bool {
        if sample.fetched != self.fetched {
            self.fetched = sample.fetched;
            self.fetched_since_restart = true;
            self.retry_ticks = FIRST_RETRY_TICKS;
            self.quiet_ticks = 0;
            return false;
        }
        if !sample.waiting {
            self.quiet_ticks = 0;
            return false;
        }
        self.quiet_ticks += 1;
        let patience = if self.fetched_since_restart && sample.peers == 0 {
            TICKS_WITHOUT_PEERS
        } else {
            self.retry_ticks
        };
        if self.quiet_ticks < patience {
            return false;
        }
        if !self.fetched_since_restart {
            self.retry_ticks = (self.retry_ticks * 2).min(LAST_RETRY_TICKS);
        }
        self.fetched = 0;
        self.fetched_since_restart = false;
        self.quiet_ticks = 0;
        true
    }
}

#[derive(Debug, Default)]
pub(crate) struct Demand {
    waiting_reads: AtomicUsize,
    held_back: AtomicBool,
    stall: Mutex<Stall>,
}

impl Demand {
    pub(crate) fn hold_back(&self, held_back: bool) {
        self.held_back.store(held_back, Ordering::Relaxed);
    }

    pub(crate) fn read_started_waiting(&self) {
        self.waiting_reads.fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn read_stopped_waiting(&self) {
        self.waiting_reads.fetch_sub(1, Ordering::Relaxed);
    }

    pub(crate) fn should_restart(&self, fetched: u64, peers: u32) -> bool {
        let waiting = self.waiting_reads.load(Ordering::Relaxed) > 0
            && !self.held_back.load(Ordering::Relaxed);
        self.stall
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .should_restart(Sample {
                waiting,
                fetched,
                peers,
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ticks_until_restart(stall: &mut Stall, sample: Sample) -> Option<u32> {
        (1..=1000).find(|_| stall.should_restart(sample))
    }

    fn stuck(fetched: u64, peers: u32) -> Sample {
        Sample {
            waiting: true,
            fetched,
            peers,
        }
    }

    #[test]
    fn a_torrent_that_lost_every_peer_restarts_in_three_seconds() {
        let mut stall = Stall::default();
        assert!(!stall.should_restart(stuck(10, 1)));
        assert_eq!(ticks_until_restart(&mut stall, stuck(10, 0)), Some(3));
    }

    #[test]
    fn silent_peers_and_a_new_torrent_get_thirty_seconds() {
        let mut stall = Stall::default();
        assert_eq!(ticks_until_restart(&mut stall, stuck(0, 0)), Some(30));

        let mut stall = Stall::default();
        assert!(!stall.should_restart(stuck(10, 1)));
        assert_eq!(ticks_until_restart(&mut stall, stuck(10, 1)), Some(30));
    }

    #[test]
    fn restarts_without_any_data_are_spaced_out_until_data_arrives() {
        let mut stall = Stall::default();
        assert!(!stall.should_restart(stuck(10, 1)));
        let waits: Vec<_> = [10, 0, 0, 0, 0, 0, 0]
            .into_iter()
            .map(|fetched| ticks_until_restart(&mut stall, stuck(fetched, 0)))
            .collect();
        assert_eq!(
            waits,
            [3, 30, 60, 120, 240, 300, 300].map(Some),
            "the trackers are not flooded"
        );
        assert!(!stall.should_restart(stuck(5, 1)));
        assert_eq!(ticks_until_restart(&mut stall, stuck(5, 0)), Some(3));
    }

    #[test]
    fn a_torrent_nobody_waits_for_is_left_alone() {
        let demand = Demand::default();
        assert!(!demand.should_restart(10, 1));
        assert!((0..1000).all(|_| !demand.should_restart(10, 0)));

        demand.read_started_waiting();
        demand.hold_back(true);
        assert!((0..1000).all(|_| !demand.should_restart(10, 0)));

        demand.hold_back(false);
        assert_eq!(
            (1..=1000).find(|_| demand.should_restart(10, 0)),
            Some(TICKS_WITHOUT_PEERS)
        );
    }
}
