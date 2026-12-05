#include <X11/Xlib.h>
#include <X11/keysym.h>
#include <X11/extensions/XTest.h>
#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>
static void event(Display *d, KeySym sym, Bool down) {
    KeyCode code = XKeysymToKeycode(d, sym);
    if (!code) { fprintf(stderr, "missing X keycode for %lu\n", (unsigned long)sym); exit(2); }
    XTestFakeKeyEvent(d, code, down, CurrentTime); XFlush(d); usleep(25000);
}
static void tap(Display *d, KeySym sym) { event(d,sym,True); event(d,sym,False); }
static void type_char(Display *d, char c) {
    if (c == ' ') { tap(d, XK_space); return; }
    if (c >= 'A' && c <= 'Z') {
        KeySym lower = XK_a + (c - 'A'); event(d, XK_Shift_L, True); tap(d, lower); event(d, XK_Shift_L, False); return;
    }
    if (c >= 'a' && c <= 'z') { tap(d, XK_a + (c - 'a')); return; }
    if (c >= '0' && c <= '9') { tap(d, XK_0 + (c - '0')); return; }
    fprintf(stderr, "unsupported char %d\n", c); exit(2);
}
int main(int argc, char **argv) {
    if (argc != 2) return 2;
    Display *d = XOpenDisplay(NULL);
    if (!d) { fputs("XOpenDisplay failed\n", stderr); return 2; }
    Window w = (Window)strtoull(argv[1], NULL, 0);
    XWindowAttributes a;
    if (!XGetWindowAttributes(d, w, &a)) { fputs("window attributes failed\n", stderr); return 2; }
    int rx = 0, ry = 0; Window child = None;
    XTranslateCoordinates(d, w, DefaultRootWindow(d), 145, 158, &rx, &ry, &child);
    XSetInputFocus(d, w, RevertToParent, CurrentTime);
    XTestFakeMotionEvent(d, -1, rx, ry, CurrentTime); XFlush(d); usleep(150000);
    XTestFakeButtonEvent(d, 1, True, CurrentTime); XFlush(d); usleep(60000);
    XTestFakeButtonEvent(d, 1, False, CurrentTime); XFlush(d); usleep(180000);
    event(d, XK_Control_L, True); tap(d, XK_a); event(d, XK_Control_L, False);
    for (const char *p = "X11 Lifecycle"; *p; ++p) type_char(d, *p);
    XFlush(d); usleep(500000);
    printf("window=0x%lx geom=%dx%d+%d+%d name-field-root=(%d,%d) focus=tested\n",
           w, a.width, a.height, a.x, a.y, rx, ry);
    XCloseDisplay(d);
    return 0;
}
