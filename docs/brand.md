# ByteBroom brand assets

Use these files to link to ByteBroom, feature it in a project, or write about it.

## Logos

All logos have transparent backgrounds. The previews follow your theme. Choose the `-light` file for a light background and the plain filename for a dark one.

| Preview | Best for | Download |
| --- | --- | --- |
| <picture><source media="(prefers-color-scheme: dark)" srcset="../public/brand/horizontal.svg"><img src="../public/brand/horizontal-light.svg" width="200" alt="ByteBroom horizontal logo"></picture> | Headers, footers, sponsor rows and text links | Dark background [SVG](https://raw.githubusercontent.com/Shilo/ByteBroom/main/public/brand/horizontal.svg)<br>Light background [SVG](https://raw.githubusercontent.com/Shilo/ByteBroom/main/public/brand/horizontal-light.svg) |
| <picture><source media="(prefers-color-scheme: dark)" srcset="../public/brand/stacked.svg"><img src="../public/brand/stacked-light.svg" width="140" alt="ByteBroom stacked logo"></picture> | Centered placements, cards and README headers | Dark background [SVG](https://raw.githubusercontent.com/Shilo/ByteBroom/main/public/brand/stacked.svg)<br>Light background [SVG](https://raw.githubusercontent.com/Shilo/ByteBroom/main/public/brand/stacked-light.svg) |

## Icons

The app icon has its own green background. The broom, called the mark, is transparent.

| Preview | Best for | Download |
| --- | --- | --- |
| <img src="../public/brand/icon.svg" width="80" alt="ByteBroom broom on a green tile"> | Avatars, app tiles and square links at 32 px and larger | [SVG](https://raw.githubusercontent.com/Shilo/ByteBroom/main/public/brand/icon.svg) · [PNG 1024 px](https://raw.githubusercontent.com/Shilo/ByteBroom/main/public/brand/icon.png) |
| <picture><source media="(prefers-color-scheme: dark)" srcset="../public/brand/mark.svg"><img src="../public/brand/mark-light.svg" width="64" alt="ByteBroom broom"></picture> | The broom alone, where the name already appears nearby | Dark background [SVG](https://raw.githubusercontent.com/Shilo/ByteBroom/main/public/brand/mark.svg)<br>Light background [SVG](https://raw.githubusercontent.com/Shilo/ByteBroom/main/public/brand/mark-light.svg) |
| <img src="../public/brand/favicon.svg" width="32" alt="ByteBroom favicon"> | Browser tabs and small links | [SVG](https://raw.githubusercontent.com/Shilo/ByteBroom/main/public/brand/favicon.svg) · [ICO 16 to 48 px](https://raw.githubusercontent.com/Shilo/ByteBroom/main/public/brand/favicon.ico) · [PNG 16 px](https://raw.githubusercontent.com/Shilo/ByteBroom/main/public/brand/favicon-16.png) · [32 px](https://raw.githubusercontent.com/Shilo/ByteBroom/main/public/brand/favicon-32.png) · [48 px](https://raw.githubusercontent.com/Shilo/ByteBroom/main/public/brand/favicon-48.png) |

## Social preview

Link previews and the GitHub repository share this 1280 × 640 image. [Download PNG](https://raw.githubusercontent.com/Shilo/ByteBroom/main/public/og.png).

<img src="../public/og.png" alt="A broom sweeps a wave of zeros and ones around the name ByteBroom and the line Sweep away dev trash and turn wasted bytes into free space" width="640">

## Colors

| Name | Hex | Use |
| --- | --- | --- |
| Broom green | `#1F6F5C` | Icon tile; "Broom" and the handle on light backgrounds |
| Straw | `#F2C14E` | Bristles; "Broom" on dark backgrounds |
| Cream | `#F3E6C8` | Handle and "Byte" on dark backgrounds |
| Brick | `#D9573F` | Band that holds the bristles |
| Bark | `#B9862A` | Lines in the bristles |
| Ink | `#181C1A` | "Byte" on light backgrounds |
| Mint | `#7FD0B6` | Bytes on the social preview |
| Night | `#141716` | Social preview background |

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
- Keep the proportions and colors intact. Don't stretch, rotate, recolor or add effects to the artwork.
- Use a plain background with enough contrast. Use the icon if the name would be too small.
- Don't use the artwork as your own mark or suggest that ByteBroom endorses or sponsors your project.

ByteBroom uses the [MIT license](../LICENSE). For questions about the artwork, [open an issue](https://github.com/Shilo/ByteBroom/issues/new).

---

## Maintaining the brand artwork

This section is for contributors.

The logo puts the broom of the app icon next to the name, without the green square. "Broom" has the color of the bristles on dark backgrounds and the green of the icon on light ones. The name is set in Outfit under the Open Font License. The letters are outlined paths, so no font has to be installed.

### Masters

| File | What it is |
| --- | --- |
| [src-tauri/icons/icon.svg](../src-tauri/icons/icon.svg) | The app icon |
| [src-tauri/icons/icon.ico](../src-tauri/icons/icon.ico) | The same icon in the sizes Windows uses; the favicons come from it |
| [scripts/brand/wordmark.svg](../scripts/brand/wordmark.svg) | The name |
| [scripts/brand/og-tagline.svg](../scripts/brand/og-tagline.svg) | The catchphrase of the social preview |

### Rebuild the exports

Run the [brand script](../scripts/brand.py) from the repository root with [uv](https://docs.astral.sh/uv/). It makes everything in [public/](../public/). Commit the results with the masters.

```sh
uv run scripts/brand.py
```

### Update the social preview

[og.png](../public/og.png) is an opaque 1280 × 640 PNG under 1 MB. Keep the broom and the text at least 64 px from each side and 32 px from the top and bottom, with nothing behind the text. `PATH` in the brand script is the way the wave takes. [index.html](../index.html) names the image in its Open Graph tags. After a change, update the `og:image:alt` text there and the alt text above. Then upload the same file in the [repository settings](https://github.com/Shilo/ByteBroom/settings) under **General → Social preview → Edit**, because GitHub keeps its own copy.

### Product copy

Use this paragraph for the README, the GitHub About text, `package.json` and link previews (`og:description`). The first sentence is the catchphrase.

> Sweep away dev trash and turn wasted bytes into free space. Find, review, and remove stale AI conversations, Git branches, worktrees, processes, caches, and leftover files across your development environment.
