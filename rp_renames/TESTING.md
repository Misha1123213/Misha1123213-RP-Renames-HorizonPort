# Desktop launcher test package

This folder is the first desktop-native source package for Horizon 26.3.
Open/add this folder as a native source mod in the Windows launcher and allow
native code when prompted.

The manifest pins:
- Horizon: `f1bb66f353cf67f2aa4665293fc75c8d91186fc7`
- horizon-mixins: `e59da9094f0c2fdda6c627fe9eff22dec6a906f0`

This is a test candidate, not a validated release. The native mixins and API
adaptation have not yet been confirmed by the target launcher build. Send the
launcher build log if it reports an error so the exact incompatibility can be
fixed. Do not install it into a world you care about before reviewing the
native-code trust prompt and keeping a backup.
