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
    wall: '#151419', floor: '#1f1c29', shadow: '#110f16', dust: '#3b3454',
    packages: ['#8468f0', '#7457e8', '#6549d4', '#573fbd', '#4a37a0'],
    copy: '#b3a2fb', page: '#ffbd66', handle: '#ffffff', straw: '#ffbd66', bin: '#4c4860', binInside: '#2a2736', name: '#ffffff', ribbon: '#37287d', empty: '#5b5378', look: '#f0b95c',
  },
};
