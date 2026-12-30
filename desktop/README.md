<picture><source media="(prefers-color-scheme: dark)" srcset="brand/apex.svg"><img src="brand/apex-dark.svg" alt="Apex 05" width="58"></picture>

# Maglev Desktop development

This is the unofficial Linux and Windows port of [Maglev](https://github.com/Kaos599/Maglev). See [setup](../docs/desktop/GETTING_STARTED.md), [tests](../docs/desktop/TESTING.md), [architecture](../docs/desktop/ARCHITECTURE.md) and [platform status](../docs/desktop/DEVELOPMENT_STATUS.md).

The shared adapter is in [engine](engine/), terminal entry in [cli](cli/) and native application in [gui](gui/). Build from the repository root. The upstream Expo package is independent.

For Linux packaging place `maglev-desktop` on PATH, [the launcher](linux/org.maglev.desktop.desktop) in `share/applications` and [hicolor assets](linux/hicolor/) under `share/icons`. Development builds do not install launcher entries. See the [GPL](../LICENSE) and [notices](../THIRD_PARTY_NOTICES.md).
