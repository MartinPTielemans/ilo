#import <Cocoa/Cocoa.h>
#import <UserNotifications/UserNotifications.h>

#include "../host.h"

void HostUserActed();
bool HostStaged();

namespace {

void (*g_clicked)(uint64_t id);
bool g_asked;

NSString* const kNeed = @"need";

}

@interface NeedsYouDelegate : NSObject <UNUserNotificationCenterDelegate>
@end

@implementation NeedsYouDelegate

- (void)userNotificationCenter:(UNUserNotificationCenter*)center
    didReceiveNotificationResponse:(UNNotificationResponse*)response
             withCompletionHandler:(void (^)(void))completionHandler {
  NSNumber* need = response.notification.request.content.userInfo[kNeed];
  if (need && [response.actionIdentifier isEqualToString:UNNotificationDefaultActionIdentifier]) {
    const uint64_t id = need.unsignedLongLongValue;
    dispatch_async(dispatch_get_main_queue(), ^{
      HostUserActed();
      [NSApp activateIgnoringOtherApps:YES];
      if (g_clicked) {
        g_clicked(id);
      }
    });
  }
  completionHandler();
}

- (void)userNotificationCenter:(UNUserNotificationCenter*)center
       willPresentNotification:(UNNotification*)notification
         withCompletionHandler:(void (^)(UNNotificationPresentationOptions))completionHandler {
  completionHandler(UNNotificationPresentationOptionBanner | UNNotificationPresentationOptionList);
}

@end

namespace {

UNUserNotificationCenter* Center() {
  static NeedsYouDelegate* delegate = [[NeedsYouDelegate alloc] init];
  UNUserNotificationCenter* center = UNUserNotificationCenter.currentNotificationCenter;
  if (!center.delegate) {
    center.delegate = delegate;
  } else if (center.delegate != delegate) {
    fprintf(stderr, "browser: needs you clicks are another's\n");
  }
  return center;
}

void Post(UNUserNotificationCenter* center, uint64_t id, NSString* title, NSString* body) {
  UNMutableNotificationContent* content = [[UNMutableNotificationContent alloc] init];
  content.title = title;
  content.body = body;
  content.userInfo = @{kNeed : @(id)};
  content.sound = nil;
  NSString* name = [NSString stringWithFormat:@"needs-you-%llu", id];
  UNNotificationRequest* request = [UNNotificationRequest requestWithIdentifier:name
                                                                        content:content
                                                                        trigger:nil];
  [center addNotificationRequest:request
           withCompletionHandler:^(NSError* error) {
             fprintf(stderr, "browser: needs you posted %llu%s%s\n", id, error ? ": " : "",
                     error ? error.localizedDescription.UTF8String : "");
           }];
}

}

bool host_app_active(void) {
  return NSApp.isActive;
}

void host_needs_you_badge(int count) {
  if (HostStaged()) {
    return;
  }
  NSApp.dockTile.badgeLabel = count > 0 ? [NSString stringWithFormat:@"%d", count] : nil;
  fprintf(stderr, "browser: dock badge %s\n",
          NSApp.dockTile.badgeLabel ? NSApp.dockTile.badgeLabel.UTF8String : "none");
}

void host_watch_needs_you(void (*clicked)(uint64_t id)) {
  g_clicked = clicked;
}

void host_needs_you_notify(uint64_t id, const char* title, const char* body) {
  if (HostStaged()) {
    return;
  }
  UNUserNotificationCenter* center = Center();
  NSString* heading = @(title);
  NSString* words = @(body);
  [center getNotificationSettingsWithCompletionHandler:^(UNNotificationSettings* settings) {
    switch (settings.authorizationStatus) {
      case UNAuthorizationStatusNotDetermined: {
        if (g_asked) {
          return;
        }
        g_asked = true;
        [center requestAuthorizationWithOptions:UNAuthorizationOptionAlert
                              completionHandler:^(BOOL granted, NSError*) {
                                fprintf(stderr, "browser: needs you asked: %s\n",
                                        granted ? "allowed" : "refused");
                                if (granted) {
                                  Post(center, id, heading, words);
                                }
                              }];
        return;
      }
      case UNAuthorizationStatusDenied:
        fprintf(stderr, "browser: needs you not allowed\n");
        return;
      default:
        Post(center, id, heading, words);
    }
  }];
}
