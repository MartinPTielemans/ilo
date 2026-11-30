#import <Cocoa/Cocoa.h>

int main(int argc, const char* argv[]) {
  @autoreleasepool {
    if (argc != 2) {
      fprintf(stderr, "usage: windows PID\n");
      return 2;
    }
    const pid_t app = atoi(argv[1]);
    NSArray* windows = CFBridgingRelease(
        CGWindowListCopyWindowInfo(kCGWindowListOptionOnScreenOnly, kCGNullWindowID));
    if (!windows) {
      fprintf(stderr, "the window server listed no windows\n");
      return 1;
    }
    for (NSDictionary* window in windows) {
      if ([window[(id)kCGWindowOwnerPID] intValue] != app) {
        continue;
      }
      CGRect bounds = CGRectZero;
      CGRectMakeWithDictionaryRepresentation((CFDictionaryRef)window[(id)kCGWindowBounds], &bounds);
      printf("%d %.0f %.0f\n", [window[(id)kCGWindowLayer] intValue], bounds.size.width,
             bounds.size.height);
    }
  }
  return 0;
}
