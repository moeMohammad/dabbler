Snatch Windows Assets
- app-icon.ico: Multi-size Windows app icon (16..256px) generated from assets/snatch-icon-1024.png.
- app-icon-{44,150,256}.png: High-DPI PNG icon scales for titlebar and shell UI.
===================================

- `app-icon.svg`: Vector source for the Windows application icon (256x256 Fluent rounded download badge).
- Before releasing via `UniversalDownloader.iss`, rasterize `app-icon.svg` into multi-resolution `app-icon.ico`
  (16, 24, 32, 48, 64, 128, 256 px) and place it alongside this file.
