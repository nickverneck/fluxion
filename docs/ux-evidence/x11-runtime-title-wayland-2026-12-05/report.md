X11 runtime title check (isolated Xvfb)

Target: release binary prototypes/workbench-ui/target/release/electrocad-workbench-prototype
SHA-256 is recorded in binary-sha256.txt.
X server package: see xvfb-package-version.txt (xorg-server-xvfb 21.1.26-1).
Xvfb command and display are recorded in xvfb-run.txt.

The screenshot-confirmed Name input occupied local client coordinates near x=25..225, y=119..155. Clicked center local (100,137), translated to root (102,137) because the app client origin was root (2,0), with 1280x800 window geometry. XTest helper output records that XGetInputFocus was app window 0x200001 before typing. It then selected all and typed “X11 Lifecycle”.

At startup and after editing, WM_CLASS remained com.electrocad.workbench. Startup WM_NAME and _NET_WM_NAME were “ElectroCAD - 48 V discharge bench”; after editing both were “ElectroCAD - X11 Lifecycle”. See startup-properties.txt, renamed-properties.txt, input.log, and window-tree.txt. before-input.png and after-input.png show the UI.

This xprop 1.2.8 build does not support the requested `xprop -root -tree` option; its failure is captured in xprop-root-tree-unsupported.txt. Used the included x11_find.c helper, which calls XQueryTree, to enumerate root child windows and obtain the top-level XID.

The name was changed in memory only to exercise the property update. The UI showed “Unsaved changes”; no Save/Open action was used, and the app was terminated without saving. No simulation action was used. Both app and Xvfb received SIGTERM and exited; the :99 socket/lock were gone and no matching processes remained.
