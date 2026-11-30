#import <Cocoa/Cocoa.h>

#include <unistd.h>

namespace {

void Post(CGEventType type, CGPoint at) {
  CGEventRef event = CGEventCreateMouseEvent(NULL, type, at, kCGMouseButtonLeft);
  if (type != kCGEventMouseMoved) {
    CGEventSetIntegerValueField(event, kCGMouseEventClickState, 1);
  }
  CGEventPost(kCGHIDEventTap, event);
  CFRelease(event);
}

}

int main(int argc, char** argv) {
  @autoreleasepool {
    if (argc != 6 || strcmp(argv[1], "drag") != 0) {
      fprintf(stderr, "usage: pointer drag X Y X2 Y2\n");
      return 2;
    }
    const char* actions = getenv("GITHUB_ACTIONS");
    if (!actions || strcmp(actions, "true") != 0) {
      fprintf(stderr, "pointer moves the real pointer, so it runs only in a GitHub Actions job\n");
      return 2;
    }
    if (!AXIsProcessTrusted()) {
      fprintf(stderr, "pointer's process hasn't Accessibility, so macOS would drop its events\n");
      return 1;
    }
    const CGPoint from = CGPointMake(atof(argv[2]), atof(argv[3]));
    const CGPoint to = CGPointMake(atof(argv[4]), atof(argv[5]));
    CGEventRef now = CGEventCreate(NULL);
    const CGPoint was = CGEventGetLocation(now);
    CFRelease(now);
    Post(kCGEventMouseMoved, from);
    usleep(100000);
    Post(kCGEventLeftMouseDown, from);
    usleep(150000);
    const int steps = 15;
    for (int step = 1; step <= steps; step++) {
      Post(kCGEventLeftMouseDragged,
           CGPointMake(from.x + (to.x - from.x) * step / steps,
                       from.y + (to.y - from.y) * step / steps));
      usleep(16000);
    }
    usleep(150000);
    Post(kCGEventLeftMouseUp, to);
    usleep(150000);
    Post(kCGEventMouseMoved, was);
    printf("dragged %.0f %.0f to %.0f %.0f\n", from.x, from.y, to.x, to.y);
    return 0;
  }
}
