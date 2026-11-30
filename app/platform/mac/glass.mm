#import <Cocoa/Cocoa.h>
#import <objc/runtime.h>

#include "glass.h"

namespace {

char g_glass_key;

struct Shape {
  NSRect plate;
  double radius;
  NSSize size;
};
char g_shape_key;

bool SameShape(const Shape& a, const Shape& b) {
  return NSEqualRects(a.plate, b.plate) && a.radius == b.radius && NSEqualSizes(a.size, b.size);
}

}

bool host_set_glass(void* ui_view,
                    double left,
                    double top,
                    double width,
                    double height,
                    double radius,
                    double opacity,
                    bool light) {
  NSView* view = (__bridge NSView*)ui_view;
  NSView* holder = view.superview;
  const NSSize size = view.bounds.size;
  if (!holder || size.width <= 0 || size.height <= 0) {
    return false;
  }
  NSVisualEffectView* glass = objc_getAssociatedObject(view, &g_glass_key);
  if (!glass) {
    glass = [[NSVisualEffectView alloc] initWithFrame:view.frame];
    glass.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
    glass.blendingMode = NSVisualEffectBlendingModeBehindWindow;
    glass.material = NSVisualEffectMaterialHUDWindow;
    glass.state = NSVisualEffectStateActive;
    [holder addSubview:glass positioned:NSWindowBelow relativeTo:view];
    objc_setAssociatedObject(view, &g_glass_key, glass, OBJC_ASSOCIATION_RETAIN_NONATOMIC);
  }
  const NSRect plate = NSMakeRect(left, top, width, height);
  const Shape shape{plate, radius, size};
  NSValue* drawn = objc_getAssociatedObject(view, &g_shape_key);
  Shape was{};
  if (drawn) {
    [drawn getValue:&was size:sizeof(was)];
  }
  if (!drawn || !SameShape(was, shape)) {
    NSImage* mask = [NSImage imageWithSize:size
                                   flipped:YES
                            drawingHandler:^BOOL(NSRect) {
                              [NSColor.blackColor setFill];
                              [[NSBezierPath bezierPathWithRoundedRect:plate
                                                               xRadius:radius
                                                               yRadius:radius] fill];
                              return YES;
                            }];
    mask.resizingMode = NSImageResizingModeStretch;
    glass.maskImage = mask;
    objc_setAssociatedObject(view, &g_shape_key,
                             [NSValue valueWithBytes:&shape objCType:@encode(Shape)],
                             OBJC_ASSOCIATION_RETAIN_NONATOMIC);
  }
  glass.alphaValue = opacity;
  glass.appearance =
      [NSAppearance appearanceNamed:light ? NSAppearanceNameAqua : NSAppearanceNameDarkAqua];
  return true;
}
