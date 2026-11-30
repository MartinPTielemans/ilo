#import <Cocoa/Cocoa.h>
#include <signal.h>

int main(int argc, const char* argv[]) {
  @autoreleasepool {
    if (argc != 6) {
      fprintf(stderr, "usage: cover PID X Y WIDTH HEIGHT\n");
      return 2;
    }
    const pid_t ilo = atoi(argv[1]);
    NSApplication* app = NSApplication.sharedApplication;
    app.activationPolicy = NSApplicationActivationPolicyAccessory;
    const CGFloat top = NSHeight(NSScreen.screens.firstObject.frame);
    const double width = atof(argv[4]), height = atof(argv[5]);
    const NSRect frame = NSMakeRect(atof(argv[2]), top - atof(argv[3]) - height, width, height);
    NSWindow* window = [[NSWindow alloc] initWithContentRect:frame
                                                   styleMask:NSWindowStyleMaskTitled
                                                     backing:NSBackingStoreBuffered
                                                       defer:NO];
    window.releasedWhenClosed = NO;
    window.title = @"cover";
    window.backgroundColor = [NSColor colorWithSRGBRed:0.25 green:0.38 blue:0.5 alpha:1];
    [window setFrame:frame display:YES];
    [window orderFrontRegardless];
    signal(SIGTERM, SIG_IGN);
    dispatch_source_t term =
        dispatch_source_create(DISPATCH_SOURCE_TYPE_SIGNAL, SIGTERM, 0, dispatch_get_main_queue());
    dispatch_source_set_event_handler(term, ^{
      if (app.active) {
        NSRunningApplication* to =
            [NSRunningApplication runningApplicationWithProcessIdentifier:ilo];
        [app yieldActivationToApplication:to];
        [to activateFromApplication:NSRunningApplication.currentApplication options:0];
      }
      printf("cover done, active %d\n", app.active);
      fflush(stdout);
      exit(0);
    });
    dispatch_resume(term);
    dispatch_async(dispatch_get_main_queue(), ^{
      printf("cover %ld\n", (long)window.windowNumber);
      fflush(stdout);
    });
    [app run];
  }
  return 0;
}
