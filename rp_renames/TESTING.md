# Desktop launcher test package

This folder is the first desktop-native source package for Horizon 26.3.
Add this folder as a native source mod in the Windows launcher and allow
native code when prompted.

The manifest pins:
- Horizon: `f1bb66f353cf67f2aa4665293fc75c8d91186fc7`
- horizon-mixins: `e59da9094f0c2fdda6c627fe9eff22dec6a906f0`

**This is an early test candidate, not a feature-complete or validated release.**
It contains the CIT/CEM parser and the initial desktop hook adaptation for
screen lifecycle, HUD drawing, and wheel scrolling. Row-click selection and
writing the chosen name into the anvil have not yet been ported to the
desktop screen-input API. The launcher build has not yet been run against
this package, so API or mixin binding errors may still need correction.

For the first test, add the folder and run the launcher's native Build action.
If it fails, send the complete build log. If it builds, test opening an anvil
and report whether the panel appears and whether resource-pack entries are
listed. Keep a backup of any world you care about.
