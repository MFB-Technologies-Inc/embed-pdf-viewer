// `@embedpdf/core` with the Rust kernel's `createKernel`.
import {
  createAppFunctionsFollower as createUpstreamFollower,
  type AppFunctions,
  type AppFunctionsInput,
} from '@embedpdf/core';
import { followPrinter } from '../app-functions';

export * from '@embedpdf/core';
export { createKernel } from '../kernel';

/**
 * Upstream's `createAppFunctionsFollower`, which also tells the Rust kernel's bridge which printer
 * each followed one prints with now: a print keeps the app's own printer from its start to its end.
 */
export function createAppFunctionsFollower(): (given: AppFunctionsInput) => AppFunctions {
  const follow = createUpstreamFollower();
  return (given) => {
    const functions = follow(given);
    if (functions.printer && given.printer) followPrinter(functions.printer, given.printer);
    return functions;
  };
}
