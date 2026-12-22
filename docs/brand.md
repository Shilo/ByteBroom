# ByteBroom brand assets

Use these files to link to ByteBroom, feature it in a project, or write about it.

The icon is a solid B, the sign for a byte, with a broom inside.

## Logos

All logos have transparent backgrounds. In the horizontal logo, the icon is the first letter of the name. The previews follow your theme. Choose the `-light` file for a light background and the plain filename for a dark one.

| Preview | Best for | Download |
| --- | --- | --- |
| <picture><source media="(prefers-color-scheme: dark)" srcset="../public/brand/horizontal.svg"><img src="../public/brand/horizontal-light.svg" width="200" alt="ByteBroom horizontal logo"></picture> | Headers, footers, sponsor rows and text links | Dark background [SVG](https://raw.githubusercontent.com/Shilo/ByteBroom/main/public/brand/horizontal.svg)<br>Light background [SVG](https://raw.githubusercontent.com/Shilo/ByteBroom/main/public/brand/horizontal-light.svg) |
| <picture><source media="(prefers-color-scheme: dark)" srcset="../public/brand/stacked.svg"><img src="../public/brand/stacked-light.svg" width="140" alt="ByteBroom stacked logo"></picture> | Centered placements, cards and README headers | Dark background [SVG](https://raw.githubusercontent.com/Shilo/ByteBroom/main/public/brand/stacked.svg)<br>Light background [SVG](https://raw.githubusercontent.com/Shilo/ByteBroom/main/public/brand/stacked-light.svg) |

## Icons

The icon has no background: the B is its whole shape, and the same file works on light and dark. The mark is the icon in one color, with the broom cut out.

| Preview | Best for | Download |
| --- | --- | --- |
| <img src="../public/brand/icon.svg" width="80" alt="ByteBroom icon, a violet B with a broom inside"> | Avatars, app lists and square links at 32 px and larger | [SVG](https://raw.githubusercontent.com/Shilo/ByteBroom/main/public/brand/icon.svg) · [PNG 1024 px](https://raw.githubusercontent.com/Shilo/ByteBroom/main/public/brand/icon.png) |
| <picture><source media="(prefers-color-scheme: dark)" srcset="../public/brand/mark.svg"><img src="../public/brand/mark-light.svg" width="64" alt="ByteBroom mark, a B with a broom cut out"></picture> | One-color printing, and colored backgrounds that clash with violet | Dark background [SVG](https://raw.githubusercontent.com/Shilo/ByteBroom/main/public/brand/mark.svg)<br>Light background [SVG](https://raw.githubusercontent.com/Shilo/ByteBroom/main/public/brand/mark-light.svg) |
| <img src="../public/brand/favicon.svg" width="32" alt="ByteBroom favicon"> | Browser tabs and small links, with fewer details | [SVG](https://raw.githubusercontent.com/Shilo/ByteBroom/main/public/brand/favicon.svg) · [ICO 16 to 48 px](https://raw.githubusercontent.com/Shilo/ByteBroom/main/public/brand/favicon.ico) · [PNG 16 px](https://raw.githubusercontent.com/Shilo/ByteBroom/main/public/brand/favicon-16.png) · [32 px](https://raw.githubusercontent.com/Shilo/ByteBroom/main/public/brand/favicon-32.png) · [48 px](https://raw.githubusercontent.com/Shilo/ByteBroom/main/public/brand/favicon-48.png) |

## Social preview

Link previews and the GitHub repository share this 1280 × 640 image. [Download PNG](https://raw.githubusercontent.com/Shilo/ByteBroom/main/public/og.png).

<img src="../public/og.png" alt="A broom pushes a pile of violet blocks aside, next to the name ByteBroom and the line Sweep away dev trash and turn wasted bytes into free space" width="640">

## Colors

| Name | Hex | Use |
| --- | --- | --- |
| Violet | `#7457E8` | The B; "Broom" on light backgrounds |
| Straw | `#FFBD66` | Bristles |
| White | `#FFFFFF` | Handle; the mark on dark backgrounds |
| Lilac | `#B3A2FB` | "Broom" on dark backgrounds; buttons and links in the dark app window |
| Ink | `#1C1830` | "Byte" and the mark on light backgrounds; text in the light app window |
| Snow | `#F3F1FA` | "Byte" on dark backgrounds; the catchphrase on the social preview |
| Night | `#151419` | Background of the social preview, the installer picture, and the dark app window |
| Plum | `#4A37A0` | Dark blocks on the social preview |

The app window uses the same violet family. Its buttons and links are a darker violet, `#5F41D6`, in the light window, so that text on them is easy to read. Its grays have a touch of violet. Warnings stay amber and delete buttons stay red, so that they never look like the brand. All colors of the window are at the top of [style.css](../src/style.css).

## Link to ByteBroom

Save both horizontal SVGs in your site's `/brand/` folder. This link follows the reader's color preference. If your header stays dark in both themes, use `horizontal.svg` throughout.

```html
<a href="https://github.com/Shilo/ByteBroom">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="/brand/horizontal.svg">
    <img src="/brand/horizontal-light.svg" alt="ByteBroom" width="202" height="44">
  </picture>
</a>
```

For a square link, save `icon.svg` in the same folder.

```html
<a href="https://github.com/Shilo/ByteBroom">
  <img src="/brand/icon.svg" alt="ByteBroom" width="48" height="48">
</a>
```

## Usage guidelines

- Write **ByteBroom** as one word with two capital Bs.
- Leave at least the width of the broom's handle clear around the logo.
- Don't put the icon on a tile or in a frame. It has its own shape.
- Keep the proportions and colors intact. Don't stretch, rotate, recolor or add effects to the artwork.
- Use a plain background with enough contrast. On a violet or strongly colored one, use the mark. Use the icon if the name would be too small.
- Don't use the artwork as your own mark or suggest that ByteBroom endorses or sponsors your project.

ByteBroom uses the [MIT license](../LICENSE). For questions about the artwork, [open an issue](https://github.com/Shilo/ByteBroom/issues/new).

---

## Maintaining the brand artwork

This section is for contributors.

The icon follows the [Windows guidelines](https://learn.microsoft.com/en-us/windows/apps/design/iconography/app-icon-design): one solid shape, one literal picture, few details, and enough contrast on light and dark. The exception is the letter, because B means byte. The taskbar shows it at only 24 px, so the small sizes have their own drawings on whole pixels. The name is set in Nunito under the Open Font License. The letters are outlined paths, so no font has to be installed.

### Masters

| File | What it is |
| --- | --- |
| [src-tauri/icons/icon.svg](../src-tauri/icons/icon.svg) | The app icon |
| [scripts/brand/icon-16.svg](../scripts/brand/icon-16.svg) | The icon for 16 and 32 px |
| [scripts/brand/icon-24.svg](../scripts/brand/icon-24.svg) | The icon for 24 and 48 px |
| [scripts/brand/wordmark.svg](../scripts/brand/wordmark.svg) | The name; its first path is the B that the icon replaces |
| [scripts/brand/og-tagline.svg](../scripts/brand/og-tagline.svg) | The catchphrase of the social preview |

### Rebuild the exports

Run the [brand script](../scripts/brand.py) from the repository root with [uv](https://docs.astral.sh/uv/). It makes everything in [public/](../public/), and the other files in [src-tauri/icons/](../src-tauri/icons/): `icon.ico` for the app and its installer, `icon.png`, and `installer.bmp`. Commit the results with the masters.

```sh
uv run scripts/brand.py
```

### Update the social preview

[og.png](../public/og.png) is an opaque 1280 × 640 PNG under 1 MB. Keep the broom and the text at least 64 px from each side and 32 px from the top and bottom, with nothing behind the text. `pile` in the brand script draws the blocks. [index.html](../index.html) names the image in its Open Graph tags. After a change, update the `og:image:alt` text there and the alt text above. Then upload the same file in the [repository settings](https://github.com/Shilo/ByteBroom/settings) under **General → Social preview → Edit**, because GitHub keeps its own copy.

### Product copy

Use this paragraph for the README, the GitHub About text, `package.json` and link previews (`og:description`). The first sentence is the catchphrase.

> Sweep away dev trash and turn wasted bytes into free space. Find, review, and remove stale AI conversations, Git branches, worktrees, processes, caches, and leftover files across your development environment.
