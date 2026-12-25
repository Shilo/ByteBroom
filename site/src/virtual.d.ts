declare module 'virtual:heaps' {
  import type { Heap } from './scene/pile';

  const heaps: { wide: Heap; narrow: Heap };
  export default heaps;
}

declare module 'virtual:weights' {
  /** Bytes for each language. */
  const weights: Record<string, number>;
  export default weights;
}
