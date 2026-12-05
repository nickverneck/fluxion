#include <X11/Xlib.h>
#include <X11/keysym.h>
#include <X11/extensions/XTest.h>
#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>
static void key(Display *d, KeySym sym, Bool down) {
    KeyCode code = XKeysymToKeycode(d, sym);
    if (!code) { fprintf(stderr, "missing keycode for %lu\n", (unsigned long)sym); exit(2); }
    XTestFakeKeyEvent(d, code, down, CurrentTime); XFlush(d); usleep(25000);
}
static void tap(Display *d, KeySym sym) { key(d, sym, True); key(d, sym, False); }
static void type_char(Display *d, char c) {
    if (c == ' ') { tap(d, XK_space); return; }
    if (c >= 'A' && c <= 'Z') { key(d, XK_Shift_L, True); tap(d, XK_a + c - 'A'); key(d, XK_Shift_L, False); return; }
    if (c >= 'a' && c <= 'z') { tap(d, XK_a + c - 'a'); return; }
    if (c >= '0' && c <= '9') { tap(d, XK_0 + c - '0'); return; }
    fprintf(stderr, "unsupported char %d\n", c); exit(2);
}
int main(int argc, char **argv) {
    if (argc != 4) { fprintf(stderr, "usage: %s window-id local-x local-y\n", argv[0]); return 2; }
    Display *d = XOpenDisplay(NULL);
    if (!d) { fputs("XOpenDisplay failed\n", stderr); return 2; }
    Window w = (Window)strtoull(argv[1], NULL, 0);
    int lx = atoi(argv[2]), ly = atoi(argv[3]);
    XWindowAttributes a;
    if (!XGetWindowAttributes(d, w, &a)) { fputs("window attributes failed\n", stderr); return 2; }
    int rx = 0, ry = 0; Window child = None;
    if (!XTranslateCoordinates(d, w, DefaultRootWindow(d), lx, ly, &rx, &ry, &child)) { fputs("coordinate translation failed\n", stderr); return 2; }
    XSetInputFocus(d, w, RevertToParent, CurrentTime);
    XTestFakeMotionEvent(d, -1, rx, ry, CurrentTime); XFlush(d); usleep(150000);
    XTestFakeButtonEvent(d, 1, True, CurrentTime); XFlush(d); usleep(60000);
    XTestFakeButtonEvent(d, 1, False, CurrentTime); XFlush(d); usleep(350000);
    Window focus = None; int revert = 0;
    XGetInputFocus(d, &focus, &revert); XSync(d, False);
    printf("window=0x%lx geometry=%dx%d+%d+%d click_local=(%d,%d) click_root=(%d,%d) input_focus=0x%lx\n", w, a.width, a.height, a.x, a.y, lx, ly, rx, ry, focus);
    if (focus != w) { fputs("window did not retain X input focus; typing aborted\n", stderr); XCloseDisplay(d); return 3; }
    key(d, XK_Control_L, True); tap(d, XK_a); key(d, XK_Control_L, False);
    for (const char *p = "X11 Lifecycle"; *p; ++p) type_char(d, *p);
    XFlush(d); usleep(700000);
    XCloseDisplay(d);
    return 0;
}
