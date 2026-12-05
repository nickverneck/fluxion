#include <X11/Xlib.h>
#include <X11/Xutil.h>
#include <stdio.h>
#include <stdlib.h>
int main(void) {
    Display *d = XOpenDisplay(NULL);
    if (!d) return 2;
    Window root = DefaultRootWindow(d), parent = None, *children = NULL;
    unsigned int count = 0;
    if (!XQueryTree(d, root, &root, &parent, &children, &count)) return 3;
    for (unsigned int i = 0; i < count; ++i) {
        char *name = NULL; XClassHint hint = {0};
        XFetchName(d, children[i], &name);
        XGetClassHint(d, children[i], &hint);
        printf("0x%lx\t%s\t%s\t%s\n", children[i], name ? name : "",
               hint.res_name ? hint.res_name : "", hint.res_class ? hint.res_class : "");
        if (name) XFree(name);
        if (hint.res_name) XFree(hint.res_name);
        if (hint.res_class) XFree(hint.res_class);
    }
    if (children) XFree(children);
    XCloseDisplay(d);
    return 0;
}
