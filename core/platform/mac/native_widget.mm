#include "browser_core/platform/window_views.h"

#import <AppKit/AppKit.h>

#include <cstdio>
#include <utility>

#include "base/functional/callback.h"
#import "components/remote_cocoa/app_shim/native_widget_mac_nswindow.h"
#include "components/remote_cocoa/app_shim/native_widget_ns_window_bridge.h"
#include "components/remote_cocoa/common/native_widget_ns_window.mojom.h"
#include "ui/base/cocoa/window_size_constants.h"
#include "ui/views/widget/native_widget_mac.h"

namespace {

constexpr CGFloat kButtonRowHeight = 44;
constexpr CGFloat kButtonInset = 13;

}

@interface NSWindow (BrowserCorePrivate)
+ (Class)frameViewClassForStyleMask:(NSWindowStyleMask)windowStyle;
@end

@interface NSThemeFrame (BrowserCorePrivate)
- (CGFloat)_titlebarHeight;
- (void)setStyleMask:(NSUInteger)styleMask;
@end

@interface BrowserCoreWindowFrame : NativeWidgetMacNSWindowTitledFrame
@end

@implementation BrowserCoreWindowFrame {
  BOOL _inFullScreen;
}

- (CGFloat)_titlebarHeight {
  return _inFullScreen ? [super _titlebarHeight] : kButtonRowHeight;
}

- (CGFloat)_minXTitlebarWidgetInset {
  return kButtonInset;
}

- (BOOL)_shouldCenterTrafficLights {
  return YES;
}

- (void)setStyleMask:(NSUInteger)styleMask {
  _inFullScreen = (styleMask & NSWindowStyleMaskFullScreen) != 0;
  [super setStyleMask:styleMask];
}

@end

@interface BrowserCoreNSWindow : NativeWidgetMacNSWindow
- (void)finishFullScreenExit;
- (void)finishFullScreenEnter;
@end

@implementation BrowserCoreNSWindow {
  BOOL _leaving;
  NSNumber* _leavingFrom;
  BOOL _leavingMoved;
  BOOL _entering;
}

- (instancetype)initWithContentRect:(NSRect)contentRect
                          styleMask:(NSUInteger)windowStyle
                            backing:(NSBackingStoreType)bufferingType
                              defer:(BOOL)deferCreation {
  if ((self = [super initWithContentRect:contentRect
                               styleMask:windowStyle
                                 backing:bufferingType
                                   defer:deferCreation])) {
    NSNotificationCenter* center = NSNotificationCenter.defaultCenter;
    [center addObserver:self
               selector:@selector(willEnterFullScreen:)
                   name:NSWindowWillEnterFullScreenNotification
                 object:self];
    [center addObserver:self
               selector:@selector(didEnterFullScreen:)
                   name:NSWindowDidEnterFullScreenNotification
                 object:self];
    [center addObserver:self
               selector:@selector(willExitFullScreen:)
                   name:NSWindowWillExitFullScreenNotification
                 object:self];
    [center addObserver:self
               selector:@selector(didExitFullScreen:)
                   name:NSWindowDidExitFullScreenNotification
                 object:self];
    [center addObserver:self
               selector:@selector(didChangeScreen:)
                   name:NSWindowDidChangeScreenNotification
                 object:self];
  }
  return self;
}

- (void)willEnterFullScreen:(NSNotification*)notification {
  _entering = YES;
}

- (void)didEnterFullScreen:(NSNotification*)notification {
  _entering = NO;
}

- (void)willExitFullScreen:(NSNotification*)notification {
  _leaving = YES;
  _leavingFrom = self.screen.deviceDescription[@"NSScreenNumber"];
  _leavingMoved = NO;
}

- (void)didExitFullScreen:(NSNotification*)notification {
  _leaving = NO;
  _entering = NO;
}

- (void)didChangeScreen:(NSNotification*)notification {
  _leavingMoved |=
      _leaving && ![_leavingFrom isEqual:self.screen.deviceDescription[@"NSScreenNumber"]];
  [self finishFullScreenExit];
}

- (void)finishFullScreenExit {
  if (self.styleMask & NSWindowStyleMaskFullScreen) {
    return;
  }
  remote_cocoa::NativeWidgetNSWindowBridge* bridge = self.bridge;
  const bool held =
      bridge && bridge->target_fullscreen_state() && !bridge->in_fullscreen_transition();
  if (!held && !(_leaving && _leavingMoved)) {
    return;
  }
  fprintf(stderr, "browser: window full screen exit finished for AppKit\n");
  NSNotificationCenter* center = NSNotificationCenter.defaultCenter;
  if (!_leaving) {
    [center postNotificationName:NSWindowWillExitFullScreenNotification object:self];
  }
  [center postNotificationName:NSWindowDidExitFullScreenNotification object:self];
}

- (void)finishFullScreenEnter {
  if (!_entering || (self.styleMask & NSWindowStyleMaskFullScreen)) {
    return;
  }
  remote_cocoa::NativeWidgetNSWindowBridge* bridge = self.bridge;
  if (bridge && (bridge->target_fullscreen_state() || bridge->in_fullscreen_transition())) {
    return;
  }
  _entering = NO;
  fprintf(stderr, "browser: window full screen enter ended windowed, finished for AppKit\n");
  [NSNotificationCenter.defaultCenter postNotificationName:NSWindowDidExitFullScreenNotification
                                                    object:self];
}

+ (Class)frameViewClassForStyleMask:(NSWindowStyleMask)windowStyle {
  if ((windowStyle & NSWindowStyleMaskTitled) && [BrowserCoreWindowFrame class]) {
    return [BrowserCoreWindowFrame class];
  }
  return [super frameViewClassForStyleMask:windowStyle];
}

@end

namespace browser_core::platform {

namespace {

class NativeWidget : public views::NativeWidgetMac {
 public:
  NativeWidget(views::Widget* widget, base::RepeatingClosure leaving_full_screen)
      : views::NativeWidgetMac(widget), leaving_full_screen_(std::move(leaving_full_screen)) {}

  void SetFullscreen(bool fullscreen, int64_t target_display_id) override {
    NSWindow* window = GetNativeWindow().GetNativeNSWindow();
    if ([window isKindOfClass:[BrowserCoreNSWindow class]]) {
      [(BrowserCoreNSWindow*)window finishFullScreenExit];
    }
    views::NativeWidgetMac::SetFullscreen(fullscreen, target_display_id);
  }

  void OnWindowFullscreenTransitionStart() override {
    if (!IsFullscreen()) {
      leaving_full_screen_.Run();
    }
  }

  void OnWindowFullscreenTransitionComplete() override {
    NSWindow* window = GetNativeWindow().GetNativeNSWindow();
    if (IsFullscreen() || ![window isKindOfClass:[BrowserCoreNSWindow class]]) {
      return;
    }
    __weak BrowserCoreNSWindow* weak_window = (BrowserCoreNSWindow*)window;
    dispatch_async(dispatch_get_main_queue(), ^{
      [weak_window finishFullScreenEnter];
    });
  }

 protected:
  NativeWidgetMacNSWindow* CreateNSWindow(
      const remote_cocoa::mojom::CreateWindowParams* params) override {
    NativeWidgetMacNSWindow* window = [[BrowserCoreNSWindow alloc]
        initWithContentRect:ui::kWindowSizeDeterminedLater
                  styleMask:params->style_mask | NSWindowStyleMaskFullSizeContentView
                    backing:NSBackingStoreBuffered
                      defer:NO];
    window.releasedWhenClosed = NO;
    window.titlebarAppearsTransparent = YES;
    window.titleVisibility = NSWindowTitleHidden;
    if (params->animation_enabled) {
      window.animationBehavior = NSWindowAnimationBehaviorDocumentWindow;
    }
    return window;
  }

 private:
  base::RepeatingClosure leaving_full_screen_;
};

}

views::NativeWidget* NewNativeWidget(views::Widget* widget,
                                     base::RepeatingClosure leaving_full_screen) {
  return new NativeWidget(widget, std::move(leaving_full_screen));
}

}
