/**
 * CU-C5: whether a gate seed is the same run in upstream and in Rust. For
 * each seed, runs the two random gate scenarios with upstream's helper and
 * prints one line: the scenario, the seed, how many records were sent, and
 * the SHA-256 of every device's snapshot with keys sorted. The Rust test
 * `sync::tests::gate_trace` prints the same lines (SYNC_GATE_TRACE=1);
 * gate-trace.sh compares them. Run in the dev container only.
 */
import { createHash } from 'node:crypto';

import {
  Random,
  randomRun,
  SyncNetwork,
} from '../../../../../packages/engine/core/test/helpers/syncDevices';

const SEEDS = [1, 2, 3, 42, 1234, 8675309, 989769984];

function sorted(value: unknown): unknown {
  if (Array.isArray(value)) return value.map(sorted);
  if (value && typeof value === 'object') {
    return Object.fromEntries(
      Object.keys(value)
        .sort()
        .map((key) => [key, sorted((value as Record<string, unknown>)[key])]),
    );
  }
  return value;
}

function line(scenario: string, seed: number, network: SyncNetwork): string {
  const snapshots = network.devices.map((device) => sorted(device.snapshot()));
  const hash = createHash('sha256').update(JSON.stringify(snapshots)).digest('hex');
  return `${scenario}\t${seed}\t${network.devices.length}\t${network.sent.length}\t${hash}`;
}

for (const seed of SEEDS) {
  const random = new Random(seed);
  const network = new SyncNetwork({ devices: 2 + random.int(3) });
  randomRun(network, random, { edits: 40 + random.int(60), repeat: 0.25 });
  console.log(line('no-server', seed, network));
}
for (const seed of SEEDS) {
  const random = new Random(seed);
  const network = new SyncNetwork({ devices: 2 + random.int(3), server: true });
  randomRun(network, random, { edits: 40 + random.int(60), repeat: 0.25, refuse: 0.15 });
  console.log(line('server', seed, network));
}
