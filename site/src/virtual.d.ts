declare module 'virtual:heaps' {
  import type { Heap } from './scene/pile';

  const heaps: { wide: Heap; narrow: Heap };
  export default heaps;
}
