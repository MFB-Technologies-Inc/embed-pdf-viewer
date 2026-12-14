//! The Rust side of `scripts/cu-c5/gate-trace.sh`: with `SYNC_GATE_TRACE`
//! set, prints a line per seed for the two random gate scenarios, as
//! `gate-trace.ts` prints them from upstream's helper. Equal lines mean a
//! seed is the same run in both.

use serde_json::Value;

use super::devices::{DeliveryOdds, NetworkOptions, Random, SyncNetwork, canonical, random_run};
use crate::features::transfer::bundle::resource_id_of;
use crate::sync::codec::json_text;

const SEEDS: [u32; 7] = [1, 2, 3, 42, 1234, 8675309, 989769984];

fn line(scenario: &str, seed: u32, network: &SyncNetwork) -> String {
    let snapshots =
        Value::Array(network.devices.iter().map(|device| canonical(&device.snapshot())).collect());
    let id = resource_id_of(json_text(&snapshots).as_bytes()).unwrap();
    let hex = id.trim_start_matches("sha256-");
    format!("{scenario}\t{seed}\t{}\t{}\t{hex}", network.devices.len(), network.sent.len())
}

#[test]
fn gate_trace() {
    if std::env::var_os("SYNC_GATE_TRACE").is_none() {
        return;
    }
    for seed in SEEDS {
        let mut random = Random::new(seed);
        let mut network = SyncNetwork::with_devices(2 + random.int(3));
        let edits = 40 + random.int(60);
        random_run(&mut network, &mut random, edits, DeliveryOdds { repeat: 0.25, refuse: 0.0 });
        println!("{}", line("no-server", seed, &network));
    }
    for seed in SEEDS {
        let mut random = Random::new(seed);
        let devices = 2 + random.int(3);
        let mut network =
            SyncNetwork::new(NetworkOptions { devices, server: true, ..NetworkOptions::default() });
        let edits = 40 + random.int(60);
        random_run(&mut network, &mut random, edits, DeliveryOdds { repeat: 0.25, refuse: 0.15 });
        println!("{}", line("server", seed, &network));
    }
}
