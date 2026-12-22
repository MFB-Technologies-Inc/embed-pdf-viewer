// @vitest-environment happy-dom
/**
 * React's `<Viewer sync={...}>` over the Rust kernel: upstream's `take a sync written inline`
 * (`packages/framework/react/test/use-documents.test.tsx`) with `@embedpdf/core` resolved to the
 * Rust kernel for the framework's own imports (`vitest.config.ts`). A connection written inline is
 * a new object at every render; the viewer's follower turns it into one connection, which must
 * cross into the kernel as the same setting (`syncSetting` in `src/sync.ts`), or every render
 * would change the setting and connect anew.
 */
import * as React from 'react';
import { act, cleanup, render, waitFor } from '@testing-library/react';
import { afterEach, beforeAll, expect, test, vi } from 'vitest';
import { clientSync, type DocumentHandle, type Engine, type Kernel } from '@embedpdf/core';
import { LOCAL_ENGINE_BRAND } from '@embedpdf/core/testing';
import { Viewer } from '../../framework/react/src/runtime';

import { WasmKernel, set_host_bytes_source, set_host_release } from '../wasm-node/epdf_web.js';
import { hostBytes, releaseHost } from '../src/engine-bridge';
import { kernelCounts, setWasmKernel } from '../src';

beforeAll(() => {
  setWasmKernel(WasmKernel);
  set_host_bytes_source(hostBytes);
  set_host_release(releaseHost);
});

afterEach(cleanup);

/** A local engine's documents, which track records in client order: upstream's `syncEngine`. */
function syncEngine() {
  return {
    open: vi.fn((input: { id: string }, _options?: object) =>
      Promise.resolve({
        id: input.id,
        [LOCAL_ENGINE_BRAND]: true,
        sync: { order: 'client', onChange: () => () => {} },
        events: { subscribe: () => () => {}, lastServerSequence: () => null },
        pages: { list: () => Promise.resolve({ pageCount: 0, labels: [], pages: [] }) },
        security: { allows: () => true },
        with() {
          return this;
        },
        setWorkingSet: () => {},
        close: () => Promise.resolve(),
      } as unknown as DocumentHandle),
    ),
    destroy: () => Promise.resolve(),
  };
}

test('a sync written inline is the same setting at every render, and a document connects with the latest', async () => {
  let kernel: Kernel | null = null;
  const connected: string[] = [];
  const engine = syncEngine();
  const plugins: never[] = [];
  const viewer = (room: string | null) =>
    React.createElement(
      Viewer,
      {
        engine: engine as unknown as Engine,
        plugins,
        onReady: (ready: Kernel) => (kernel = ready),
        ...(room === null
          ? {}
          : {
              sync: clientSync(({ id }) => void connected.push(`${room}: ${id}`)),
              annotationNamePrefix: 'dana:',
            }),
      },
      React.createElement('span', { 'data-testid': 'probe' }),
    );
  const { rerender, getByTestId, unmount } = render(viewer('first'));
  await waitFor(() => getByTestId('probe'));
  await waitFor(() => expect(kernel).not.toBeNull());
  const sync = kernel!.getSettings().sync;
  const changes = vi.fn();
  kernel!.onSettingsChanged(changes);

  // Each render writes a new connection: the setting stays the one it was.
  rerender(viewer('second'));
  rerender(viewer('third'));
  expect(changes).not.toHaveBeenCalled();
  expect(kernel!.getSettings().sync).toBe(sync);
  expect(kernelCounts(kernel!).syncConnections).toBe(1);

  await act(() => kernel!.documents.open({ kind: 'bytes', id: 'a', bytes: new Uint8Array(8) }));
  expect(connected).toEqual(['third: a']);
  expect(engine.open.mock.calls[0][1]).toEqual({ sync: 'client', annotationNamePrefix: 'dana:' });

  // The props left out are their defaults: no sync, no prefix.
  rerender(viewer(null));
  await waitFor(() => expect(kernel!.getSettings().sync).toBeNull());
  expect(kernel!.getSettings().annotationNamePrefix).toBeNull();
  // The connection the kernel was built with stays for a reset.
  expect(kernelCounts(kernel!).syncConnections).toBe(1);
  unmount();
}, 30_000);
