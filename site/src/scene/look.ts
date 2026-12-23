// The colors of the scene. They are those of docs/brand.md, with shades of violet between them for the light from above.
import type { Theme } from '../theme';

export interface Look {
  wall: string;
  floor: string;
  shadow: string;
  dust: string;
  /** Violet from the top of the heap to the bottom. */
  packages: string[];
  copy: string;
  page: string;
  handle: string;
  straw: string;
  bin: string;
  binInside: string;
  name: string;
  ribbon: string;
  /** The outline of what may go, and of what needs a look first. */
  empty: string;
  look: string;
}

export const LOOKS: Record<Theme, Look> = {
  light: {
    wall: '#f3f1fa', floor: '#e3ddf6', shadow: '#cbc2ea', dust: '#b9afdd',
    packages: ['#8468f0', '#7457e8', '#6549d4', '#573fbd', '#4a37a0'],
    copy: '#b3a2fb', page: '#ffbd66', handle: '#1c1830', straw: '#ffbd66', bin: '#1c1830', binInside: '#37305a', name: '#ffffff', ribbon: '#37287d', empty: '#a99ed0', look: '#8a4b00',
  },
  dark: {
    wall: '#151419', floor: '#1f1c29', shadow: '#110f16', dust: '#4a4269',
    // Brighter than by day, so that every block and the bin stand out from the night.
    packages: ['#9078f5', '#8468f0', '#7457e8', '#6b50dd', '#644bd3'],
    copy: '#c3b5ff', page: '#ffbd66', handle: '#ffffff', straw: '#ffbd66', bin: '#767193', binInside: '#443f5a', name: '#ffffff', ribbon: '#37287d', empty: '#776d9c', look: '#f0b95c',
  },
};
