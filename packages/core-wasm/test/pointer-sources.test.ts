/**
 * D-2 (upstream #1204) in the browser Rust viewer. The viewer's pointer sources are upstream's
 * own `attachPagePointer` and `createStageSurface` from `@embedpdf/web`, unchanged; here they
 * drive the Rust interaction plugin instead of a fake hub. First the table of upstream
 * `packages/framework/web/test/pointer-sources.test.ts`, every row for both sources, the hub
 * being the Rust plugin's host capability with a recorder in front: the same samples reach it,
 * and it takes each of them. Then what the samples do to the Rust handlers: a leave with no
 * press ends the annotation hover (`onHoverChanged` with `null`) and the armed stamp's ghost; a
 * press that ends outside ends them after its up; a finger's leave sends nothing; a second
 * finger cancels a finger's drawing, so the square lands nowhere, where one finger's drag
 * draws it; and the place handler's own up ends the ghost, with no page-less move after it.
 */
import { readFile } from 'node:fs/promises';
import { afterAll, afterEach, beforeAll, describe, expect, it, test, vi } from 'vitest';
import { createLocalEngine } from '@embedpdf/engine';
import type { Kernel, PageRef } from '@embedpdf/core';
import { AnnotationToken } from '@embedpdf/plugin-annotation/contract/host';
import { InteractionToken } from '@embedpdf/plugin-interaction';
import { InteractionToken as InteractionHostToken } from '@embedpdf/plugin-interaction/contract/host';

import { attachPagePointer, type PagePointerPage } from '../../framework/web/src/page-pointer';
import { createStageSurface, type StageSurfaceHost } from '../../framework/web/src/stage-surface';
import { asElement, fakeElement } from '../../framework/web/test/helpers/fake-element';
import { WasmKernel, set_host_bytes_source, set_host_release } from '../wasm-node/epdf_web.js';
import { hostBytes, releaseHost } from '../src/engine-bridge';
import {
  annotationPlugin,
  createKernel,
  interactionPlugin,
  setWasmKernel,
  stagePlugin,
} from '../src';

// The capabilities as the proxy hands them over, loosely typed here.
type Capability = Record<string, (...args: any[]) => any>;

let kernel: Kernel;
let page: PageRef;
let hub: Capability;
let annotation: Capability;
/** Every `onHoverChanged` the annotation plugin fired: the hovered ref, or null. */
const hovers: unknown[] = [];

/** A PNG header for a 100 by 50 image: the stamp to arm. */
const PNG = new Uint8Array([
  0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 0x0d, 0x49, 0x48, 0x44, 0x52, 0, 0, 0,
  100, 0, 0, 0, 50, 1,
]);

beforeAll(async () => {
  setWasmKernel(WasmKernel);
  set_host_bytes_source(hostBytes);
  set_host_release(releaseHost);
  const bytes = new Uint8Array(
    await readFile(new URL('../../engine/main/test/fixtures/hello_world.pdf', import.meta.url)),
  );
  kernel = createKernel({
    engine: createLocalEngine({ runtime: { prefer: 'wasm' } }),
    plugins: [stagePlugin(), interactionPlugin(), annotationPlugin()],
  });
  await kernel.start();
  await kernel.documents.open({ kind: 'bytes', id: 'fixture', bytes }, { scope: ['*'] });
  const stage = kernel.capability({ name: 'stage' } as never, 'fixture') as Capability;
  stage.setViewportSize({ width: 800, height: 600 });
  page = stage.listVisiblePages()[0].ref;
  hub = kernel.capability(InteractionHostToken, 'fixture') as unknown as Capability;
  annotation = kernel.capability(AnnotationToken, 'fixture') as unknown as Capability;
  annotation.onHoverChanged((event: { ref: unknown }) => hovers.push(event.ref));
  // A filled square under the points the steps walk (x from 110, y 100).
  await annotation.create(page, {
    subtype: 'square',
    rect: { x: 50, y: 50, width: 400, height: 100 },
    interiorColor: '#ff0000',
  });
}, 30_000);
afterAll(async () => {
  await kernel?.destroy();
});
afterEach(async () => {
  vi.unstubAllGlobals();
  if (annotation.getArmedStamp()) await annotation.stamps.disarm?.();
});

type Fake = ReturnType<typeof fakeElement>;
interface Source {
  element: Fake;
  window: Fake;
  /** Each sample the Rust hub got: its phase, and `off` when it has no page. */
  heard: string[];
}

const heardOf = (sample: { phase: string; page?: unknown }) =>
  sample.page ? sample.phase : `${sample.phase} off`;

/** The Rust hub with a recorder in front. */
const recorded = (heard: string[]) => ({
  dispatchPointer: (sample: { phase: string; page?: unknown }) => {
    heard.push(heardOf(sample));
    hub.dispatchPointer(sample);
  },
});

/** Upstream's Stage source, the page under every point being the document's first. */
function stageSource(): Source {
  const heard: string[] = [];
  const win = fakeElement({
    devicePixelRatio: 1,
    matchMedia: () => ({ addEventListener() {}, removeEventListener() {} }),
  });
  vi.stubGlobal('window', win);
  vi.stubGlobal(
    'ResizeObserver',
    class {
      observe() {}
      disconnect() {}
    },
  );
  vi.stubGlobal('requestAnimationFrame', () => 1);
  vi.stubGlobal('cancelAnimationFrame', () => {});
  const element = fakeElement({
    clientWidth: 800,
    clientHeight: 600,
    scrollLeft: 0,
    scrollTop: 0,
    getBoundingClientRect: () => ({ left: 0, top: 0, right: 800, bottom: 600 }),
  });
  const stage: StageSurfaceHost = {
    panBy: () => {},
    zoomAround: () => {},
    beginGesture: () => {},
    endGesture: () => {},
    fling: () => {},
    isMoving: () => false,
    doubleTapZoom: () => {},
    setViewportSize: () => {},
    setDevicePixelRatio: () => {},
    getPageAt: (point) => ({ ref: page, point }),
    viewportToPage: (_, point) => point,
  };
  createStageSurface(asElement(element), stage, {
    hub: {
      ...recorded(heard),
      // As upstream's table: a drawing tool is armed, so a finger presses as on a page.
      getActiveTool: () => ({ touch: 'draw' }),
      wouldClaimTouch: () => false,
    } as never,
  });
  return { element, window: win, heard };
}

/** Upstream's page source over the document's first page. */
function pageSource(): Source {
  const heard: string[] = [];
  const win = fakeElement();
  vi.stubGlobal('window', win);
  const element = fakeElement({ getBoundingClientRect: () => ({ left: 0, top: 0 }) });
  const current: PagePointerPage = {
    ref: page,
    transform: { viewScale: 1, rotation: 0, zoom: 1 },
    toPagePoint: (x, y) => ({ x, y }),
  };
  attachPagePointer(asElement(element), recorded(heard) as never, () => current);
  return { element, window: win, heard };
}

/**
 * Upstream's `play`: `pen 1 down`, `finger 2 up off`, `mouse 1 leave`. `y` is upstream's 100,
 * over the square, or another line of the page.
 */
function play(source: Source, steps: string[], y = 100): string[] {
  let x = 100;
  for (const step of steps) {
    const [who, id, what, where] = step.split(' ');
    x += 10;
    const event = {
      pointerId: Number(id),
      pointerType: who === 'finger' ? 'touch' : who,
      button: 0,
      clientX: x,
      clientY: y,
      shiftKey: false,
      altKey: false,
      ctrlKey: false,
      metaKey: false,
      preventDefault() {},
    };
    if (what === 'leave' || what === 'enter') {
      source.element.dispatch(`pointer${what}`, event);
      continue;
    }
    if (where !== 'off') source.element.dispatch(`pointer${what}`, event);
    source.window.dispatch(`pointer${what}`, event);
  }
  return source.heard;
}

// Upstream's rows, as they are.
const rows: Array<{ rule: string; steps: string[]; hub: string[] }> = [
  {
    rule: 'leaving the page ends the hover, with a move over no page',
    steps: ['mouse 1 move', 'mouse 1 move', 'mouse 1 leave'],
    hub: ['move', 'move', 'move off'],
  },
  {
    rule: 'a drag goes on outside the page, and ending there ends the hover',
    steps: [
      'mouse 1 move',
      'mouse 1 down',
      'mouse 1 move',
      'mouse 1 leave',
      'mouse 1 move off',
      'mouse 1 up off',
    ],
    hub: ['move', 'down', 'move', 'move', 'up', 'move off'],
  },
  {
    rule: 'a drag that comes back before it ends leaves a hover in place',
    steps: [
      'mouse 1 down',
      'mouse 1 leave',
      'mouse 1 move off',
      'mouse 1 enter',
      'mouse 1 move',
      'mouse 1 up',
    ],
    hub: ['down', 'move', 'move', 'up'],
  },
  {
    rule: 'another pointer leaving during a drag is not the drag ending outside',
    steps: ['pen 1 down', 'mouse 2 leave', 'pen 1 up'],
    hub: ['down', 'up'],
  },
  {
    rule: 'a finger leaves only when it lifts, so its leave says nothing',
    steps: ['finger 1 down', 'finger 1 up', 'finger 1 leave'],
    hub: ['down', 'up'],
  },
  {
    rule: "a finger outside the page neither moves nor ends a pen's drag",
    steps: [
      'pen 1 down',
      'pen 1 move',
      'finger 2 down off',
      'finger 2 move off',
      'finger 2 up off',
      'pen 1 move',
      'pen 1 up',
    ],
    hub: ['down', 'move', 'move', 'up'],
  },
  {
    rule: "a finger on the page during a pen's drag is ignored, its hover too",
    steps: [
      'pen 1 down',
      'finger 2 down',
      'finger 2 move',
      'finger 2 up',
      'pen 1 move',
      'pen 1 up',
    ],
    hub: ['down', 'move', 'up'],
  },
  {
    rule: "a second finger cancels a finger's press, and nothing starts until both lift",
    steps: [
      'finger 1 down',
      'finger 1 move',
      'finger 2 down',
      'finger 1 move',
      'finger 2 move',
      'pen 3 down',
      'pen 3 up',
      'finger 2 up',
      'finger 1 move',
      'finger 1 up',
      'finger 4 down',
    ],
    hub: ['down', 'move', 'cancel', 'down'],
  },
  {
    rule: "a cancelled pointer ends its press without a release; another's cancel does not",
    steps: ['pen 1 down', 'finger 2 cancel off', 'pen 1 move', 'pen 1 cancel', 'pen 1 up'],
    hub: ['down', 'move', 'cancel'],
  },
];

const sources = [
  ['the Stage', stageSource],
  ['a page', pageSource],
] as const;

describe.each(sources)(
  'the pointer source of %s, into the Rust interaction plugin',
  (_, source) => {
    it.each(rows)('$rule', ({ steps, hub: heard }) => {
      expect(play(source(), steps)).toEqual(heard);
      // A row that ends with a finger down leaves it pressed: lift it for the next row.
      hub.dispatchPointer({
        phase: 'cancel',
        viewport: { x: 0, y: 0 },
        project: () => null,
        modifiers: { shift: false, alt: false, ctrl: false, meta: false },
        clickCount: 1,
        pointerType: 'touch',
      });
    });
  },
);

const hovered = () => annotation.getHovered()?.ref ?? null;
const ghost = () => annotation.getImageGhost(page);
const lastHover = () => hovers[hovers.length - 1] ?? null;

describe.each(sources)('the Rust handlers, driven by the pointer source of %s', (_, source) => {
  test('a leave with no press ends the annotation hover', () => {
    play(source(), ['mouse 1 move', 'mouse 1 move']);
    expect(hovered()).not.toBeNull();
    expect(lastHover()).not.toBeNull();
    play(source(), ['mouse 1 leave']);
    expect(hovered()).toBeNull();
    expect(lastHover()).toBeNull();
  });

  test("a leave with no press ends the armed stamp's ghost", async () => {
    await annotation.stamps.arm({ source: PNG });
    const s = source();
    // Below the square: over it, its hover takes the pointer from the stamp.
    play(s, ['mouse 1 move', 'mouse 1 move'], 300);
    expect(ghost()).not.toBeNull();
    play(s, ['mouse 1 leave'], 300);
    expect(ghost()).toBeNull();
  });

  test("a press that ends outside ends the armed stamp's ghost after its up", async () => {
    await annotation.stamps.arm({ source: PNG });
    const s = source();
    play(
      s,
      ['mouse 1 move', 'mouse 1 down', 'mouse 1 move', 'mouse 1 leave', 'mouse 1 move off'],
      300,
    );
    // The press placed a stamp and the arm stays: the ghost is still up until the up.
    expect(ghost()).not.toBeNull();
    play(s, ['mouse 1 up off'], 300);
    expect(s.heard).toEqual(['move', 'down', 'move', 'move', 'up', 'move off']);
    expect(ghost()).toBeNull();
  });

  test('a press that ends outside ends the hover after its up', () => {
    const s = source();
    play(s, ['mouse 1 move', 'mouse 1 down', 'mouse 1 move', 'mouse 1 leave', 'mouse 1 move off']);
    expect(s.heard).toEqual(['move', 'down', 'move', 'move']);
    // The press holds the hover it started over the square until its up.
    expect(hovered()).not.toBeNull();
    expect(lastHover()).not.toBeNull();
    play(s, ['mouse 1 up off']);
    expect(s.heard.slice(-2)).toEqual(['up', 'move off']);
    expect(hovered()).toBeNull();
    expect(lastHover()).toBeNull();
    expect(ghost()).toBeNull();
  });

  test("a finger's leave sends nothing, and leaves the hover as it was", () => {
    play(source(), ['mouse 1 move']);
    const before = hovered();
    const s = source();
    play(s, ['finger 1 down', 'finger 1 up', 'finger 1 leave']);
    expect(s.heard).toEqual(['down', 'up']);
    expect(hovered()).toEqual(before);
  });

  test("a second finger cancels a finger's drawing: the square lands nowhere", async () => {
    // A drag tool (`touch: 'draw'`, as the Stage's hub says here): the draft starts on the down
    // and lands on the up. An armed stamp would show nothing, since the place handler places on
    // the down, before any second finger.
    const tools = kernel.capability(InteractionToken, 'fixture') as unknown as Capability;
    tools.activateTool('square');
    try {
      // The control: one finger's drag, below the existing square, draws one.
      const before = annotation.list().length;
      const drag = source();
      play(
        drag,
        ['finger 1 down', 'finger 1 move', 'finger 1 move', 'finger 1 move', 'finger 1 up'],
        300,
      );
      expect(drag.heard).toEqual(['down', 'move', 'move', 'move', 'up']);
      await expect.poll(() => annotation.list().length, { timeout: 15_000 }).toBe(before + 1);
      // The same drag with a second finger down before it lifts draws nothing.
      const count = annotation.list().length;
      const s = source();
      play(
        s,
        [
          'finger 1 down',
          'finger 1 move',
          'finger 1 move',
          'finger 2 down',
          'finger 2 up',
          'finger 1 move',
          'finger 1 up',
        ],
        300,
      );
      expect(s.heard).toEqual(['down', 'move', 'move', 'cancel']);
      await new Promise((done) => setTimeout(done, 50));
      expect(annotation.list().length).toBe(count);
    } finally {
      tools.activateTool('pointer');
    }
  });

  test("the place handler's own up ends the armed stamp's ghost", async () => {
    // A press that starts and ends on the page: no page-less move follows the up, so only
    // the place handler's `onPointerUp` (`handlers.ts:93`) can clear the ghost.
    await annotation.stamps.arm({ source: PNG });
    const s = source();
    play(s, ['mouse 1 move', 'mouse 1 move', 'mouse 1 down'], 300);
    expect(ghost()).not.toBeNull();
    play(s, ['mouse 1 up'], 300);
    expect(s.heard).toEqual(['move', 'move', 'down', 'up']);
    expect(ghost()).toBeNull();
  });
});
