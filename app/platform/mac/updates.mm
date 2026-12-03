#import <Cocoa/Cocoa.h>
#import <Security/Security.h>
#import <Sparkle/Sparkle.h>

#include <signal.h>

#include "../host.h"

bool HostStaged();

namespace {

constexpr int64_t kPrewarmLimit = 90;
constexpr int64_t kInstallWait = 15;
NSString* const kNotes = @"UpdateNotes";
NSString* const kKeySignature = @"KeychainKeySignature";
NSString* const kKeyTries = @"KeychainKeyTries";
constexpr NSInteger kKeyTriesLimit = 3;

void Log(NSString* line) {
  fprintf(stderr, "browser: %s\n", line.UTF8String);
}

SecRequirementRef CopyOwnRequirement() {
  SecCodeRef running = nullptr;
  SecStaticCodeRef code = nullptr;
  SecRequirementRef requirement = nullptr;
  if (SecCodeCopySelf(kSecCSDefaultFlags, &running) == errSecSuccess &&
      SecCodeCopyStaticCode(running, kSecCSDefaultFlags, &code) == errSecSuccess) {
    SecCodeCopyDesignatedRequirement(code, kSecCSDefaultFlags, &requirement);
  }
  if (code) CFRelease(code);
  if (running) CFRelease(running);
  return requirement;
}

NSString* OwnSignature() {
  SecRequirementRef requirement = CopyOwnRequirement();
  if (!requirement) return nil;
  CFStringRef text = nullptr;
  SecRequirementCopyString(requirement, kSecCSDefaultFlags, &text);
  CFRelease(requirement);
  return CFBridgingRelease(text);
}

NSDictionary* KeyItem(NSString* name, NSString* suffix = @"") {
  NSString* service = [NSString stringWithFormat:@"%@ Safe Storage%@", name, suffix];
  return @{
    (__bridge id)kSecClass : (__bridge id)kSecClassGenericPassword,
    (__bridge id)kSecAttrService : service,
    (__bridge id)kSecAttrAccount : name,
  };
}
NSString* const kSpare = @" (moving)";

OSStatus CopyKey(NSDictionary* item, NSData** key) {
  NSMutableDictionary* query = [item mutableCopy];
  query[(__bridge id)kSecReturnData] = @YES;
  CFTypeRef data = nullptr;
  OSStatus status = SecItemCopyMatching((__bridge CFDictionaryRef)query, &data);
  *key = CFBridgingRelease(data);
  return status;
}

OSStatus AddKey(NSDictionary* item, NSData* key) {
  NSMutableDictionary* attributes = [item mutableCopy];
  attributes[(__bridge id)kSecAttrLabel] = item[(__bridge id)kSecAttrService];
  attributes[(__bridge id)kSecValueData] = key;
  return SecItemAdd((__bridge CFDictionaryRef)attributes, nullptr);
}

OSStatus ReadBack(NSDictionary* item, NSData* key) {
  NSData* held = nil;
  OSStatus status = CopyKey(item, &held);
  return status == errSecSuccess && ![held isEqual:key] ? errSecIO : status;
}

OSStatus ReadKey(NSString* name, NSData** key, bool* stranded) {
  *stranded = false;
  OSStatus status = CopyKey(KeyItem(name), key);
  if (status != errSecItemNotFound) return status;
  OSStatus spare = CopyKey(KeyItem(name, kSpare), key);
  if (spare == errSecItemNotFound) return status;
  if (spare != errSecSuccess) {
    Log([NSString stringWithFormat:@"the cookie key's spare couldn't be read: %d", (int)spare]);
    return spare;
  }
  status = AddKey(KeyItem(name), *key);
  if (status == errSecSuccess) status = ReadBack(KeyItem(name), *key);
  Log([NSString stringWithFormat:@"the cookie key came back from its spare: %d", (int)status]);
  if (status == errSecItemNotFound) status = errSecIO;
  *stranded = status != errSecSuccess;
  return status;
}

OSStatus Regrant(NSString* name, NSData* key) {
  NSDictionary* spare = KeyItem(name, kSpare);
  SecItemDelete((__bridge CFDictionaryRef)spare);
  OSStatus status = AddKey(spare, key);
  if (status == errSecSuccess) status = ReadBack(spare, key);
  if (status == errSecSuccess) status = SecItemDelete((__bridge CFDictionaryRef)KeyItem(name));
  if (status != errSecSuccess) {
    SecItemDelete((__bridge CFDictionaryRef)spare);
    return status;
  }
  status = AddKey(KeyItem(name), key);
  if (status == errSecSuccess) status = ReadBack(KeyItem(name), key);
  if (status == errSecSuccess) SecItemDelete((__bridge CFDictionaryRef)spare);
  return status;
}

NSBundle* StagedApp(NSString* version) {
  NSString* bundle = NSBundle.mainBundle.bundleIdentifier;
  NSURL* caches = [NSFileManager.defaultManager URLsForDirectory:NSCachesDirectory
                                                       inDomains:NSUserDomainMask]
                      .firstObject;
  NSURL* root = [[caches URLByAppendingPathComponent:bundle]
      URLByAppendingPathComponent:@"org.sparkle-project.Sparkle/Installation"];
  NSDirectoryEnumerator* walk = [NSFileManager.defaultManager
                 enumeratorAtURL:root
      includingPropertiesForKeys:nil
                         options:NSDirectoryEnumerationSkipsHiddenFiles |
                                 NSDirectoryEnumerationSkipsPackageDescendants
                    errorHandler:nil];
  for (NSURL* url in walk) {
    if (walk.level > 4) {
      [walk skipDescendants];
      continue;
    }
    if (![url.pathExtension isEqual:@"app"]) continue;
    NSBundle* app = [NSBundle bundleWithURL:url];
    if ([app.bundleIdentifier isEqual:bundle] &&
        [[app objectForInfoDictionaryKey:@"CFBundleVersion"] isEqual:version]) {
      return app;
    }
  }
  return nil;
}

bool SignedLikeThisApp(NSURL* app) {
  SecRequirementRef requirement = CopyOwnRequirement();
  SecStaticCodeRef code = nullptr;
  bool alike = requirement &&
               SecStaticCodeCreateWithPath((__bridge CFURLRef)app, kSecCSDefaultFlags, &code) ==
                   errSecSuccess &&
               SecStaticCodeCheckValidity(code,
                                          kSecCSStrictValidate | kSecCSCheckNestedCode |
                                              kSecCSCheckAllArchitectures,
                                          requirement) == errSecSuccess;
  if (code) CFRelease(code);
  if (requirement) CFRelease(requirement);
  return alike;
}

bool g_follow_nightly = false;

bool g_automatic = true;

NSString* NightlyFeed() {
  id feed = [NSBundle.mainBundle objectForInfoDictionaryKey:@"NightlyFeedURL"];
  return [feed isKindOfClass:NSString.class] && [feed length] ? feed : nil;
}

}

@interface Updates : NSObject <SPUUpdaterDelegate, SPUStandardUserDriverDelegate>
@property(nonatomic) SPUStandardUpdaterController* controller;
@property(nonatomic) void (*changed)(int stage, const char* version);
@property(nonatomic, copy) dispatch_block_t installNow;
@property(nonatomic) void (*restart)(void);
@property(nonatomic, copy) dispatch_block_t relaunch;
@property(nonatomic, copy) NSString* relaunchVersion;
- (void)restartOnceWarm;
@end

@implementation Updates {
  NSMutableSet<NSString*>* _warmed;
  NSString* _warming;
  NSTask* _task;
  NSMutableArray<dispatch_block_t>* _afterWarming;
  int _stage;
}

- (instancetype)init {
  if ((self = [super init])) {
    _warmed = [NSMutableSet set];
    _afterWarming = [NSMutableArray array];
    NSNotificationCenter* center = NSNotificationCenter.defaultCenter;
    [center addObserver:self
               selector:@selector(terminating:)
                   name:NSApplicationWillTerminateNotification
                 object:nil];
  }
  return self;
}

- (void)keepNotes:(SUAppcastItem*)item {
  NSURL* url = item.fullReleaseNotesURL ?: item.releaseNotesURL;
  if (![url.scheme isEqual:@"https"]) return;
  [NSUserDefaults.standardUserDefaults
      setObject:@{@"version" : item.versionString, @"url" : url.absoluteString}
         forKey:kNotes];
}

- (void)warm:(NSString*)version then:(dispatch_block_t)then {
  if ([_warmed containsObject:version]) {
    if (then) then();
    return;
  }
  if (then) [_afterWarming addObject:then];
  if ([version isEqual:_warming]) return;
  _warming = version;
  NSDate* began = NSDate.date;
  dispatch_async(dispatch_get_global_queue(QOS_CLASS_UTILITY, 0), ^{
    NSBundle* app = StagedApp(version);
    NSString* outcome = nil;
    NSDate* checking = NSDate.date;
    if (!app) {
      outcome = @"not found";
    } else if (!SignedLikeThisApp(app.bundleURL)) {
      outcome = @"not signed as this app is";
    } else {
      Log([NSString stringWithFormat:@"update %@ signature checked in %.0f ms", version,
                                     -checking.timeIntervalSinceNow * 1000]);
      NSTask* task = [[NSTask alloc] init];
      task.executableURL = app.executableURL;
      NSMutableDictionary* environment = [NSProcessInfo.processInfo.environment mutableCopy];
      environment[@"BROWSER_PREWARM"] = @"1";
      task.environment = environment;
      task.standardInput = NSFileHandle.fileHandleWithNullDevice;
      task.standardOutput = NSFileHandle.fileHandleWithNullDevice;
      task.standardError = NSFileHandle.fileHandleWithNullDevice;
      NSError* error = nil;
      if ([task launchAndReturnError:&error]) {
        dispatch_sync(dispatch_get_main_queue(), ^{
          self->_task = task;
        });
        dispatch_after(dispatch_time(DISPATCH_TIME_NOW, kPrewarmLimit * NSEC_PER_SEC),
                       dispatch_get_main_queue(), ^{
                         if (task.running) kill(task.processIdentifier, SIGKILL);
                       });
        [task waitUntilExit];
        outcome = [NSString stringWithFormat:@"status %d", task.terminationStatus];
      } else {
        outcome = error.localizedDescription;
      }
    }
    dispatch_async(dispatch_get_main_queue(), ^{
      Log([NSString stringWithFormat:@"update %@ prewarmed in %.0f ms, %@", version,
                                     -began.timeIntervalSinceNow * 1000, outcome]);
      self->_task = nil;
      self->_warming = nil;
      [self->_warmed addObject:version];
      NSArray<dispatch_block_t>* waiting = self->_afterWarming;
      self->_afterWarming = [NSMutableArray array];
      for (dispatch_block_t next in waiting) next();
    });
  });
}

- (void)terminating:(NSNotification*)notification {
  if (_task.running) kill(_task.processIdentifier, SIGKILL);
}

- (void)tell:(int)stage item:(SUAppcastItem*)item {
  _stage = stage;
  if (self.changed) self.changed(stage, (item.displayVersionString ?: @"").UTF8String);
}

- (NSString*)feedURLStringForUpdater:(SPUUpdater*)updater {
  NSString* nightly = g_follow_nightly ? NightlyFeed() : nil;
  NSString* feed = nightly ?: [NSBundle.mainBundle objectForInfoDictionaryKey:@"SUFeedURL"];
  Log([NSString stringWithFormat:@"update feed %@", feed]);
  return nightly;
}

- (BOOL)updater:(SPUUpdater*)updater
    mayPerformUpdateCheck:(SPUUpdateCheck)updateCheck
                    error:(NSError* __autoreleasing*)error {
  [self tell:HOST_UPDATE_CHECKING item:nil];
  return YES;
}

- (BOOL)updater:(SPUUpdater*)updater
    willInstallUpdateOnQuit:(SUAppcastItem*)item
    immediateInstallationBlock:(void (^)(void))immediateInstallHandler {
  [self keepNotes:item];
  [self warm:item.versionString then:nil];
  self.installNow = immediateInstallHandler;
  [self tell:HOST_UPDATE_READY item:item];
  return YES;
}

- (void)updater:(SPUUpdater*)updater didFindValidUpdate:(SUAppcastItem*)item {
  Log([NSString stringWithFormat:@"update %@ found", item.versionString]);
  [self tell:HOST_UPDATE_FOUND item:item];
}

- (void)updater:(SPUUpdater*)updater
    willDownloadUpdate:(SUAppcastItem*)item
           withRequest:(NSMutableURLRequest*)request {
  [self tell:HOST_UPDATE_DOWNLOADING item:item];
}

- (void)updater:(SPUUpdater*)updater
    failedToDownloadUpdate:(SUAppcastItem*)item
                     error:(NSError*)error {
  Log([NSString stringWithFormat:@"update %@ download failed: %@", item.versionString,
                                 error.localizedDescription]);
  [self tell:HOST_UPDATE_FAILED item:item];
}

- (void)userDidCancelDownload:(SPUUpdater*)updater {
  [self tell:HOST_UPDATE_IDLE item:nil];
}

- (void)updater:(SPUUpdater*)updater
    userDidMakeChoice:(SPUUserUpdateChoice)choice
            forUpdate:(SUAppcastItem*)item
                state:(SPUUserUpdateState*)state {
  if (choice != SPUUserUpdateChoiceInstall) [self tell:HOST_UPDATE_IDLE item:nil];
}

- (void)updaterDidNotFindUpdate:(SPUUpdater*)updater error:(NSError*)error {
  SUAppcastItem* latest = error.userInfo[@"SULatestAppcastItemFound"];
  Log([NSString stringWithFormat:@"update none: reason %@, feed's newest %@, running %@",
                                 error.userInfo[@"SUNoUpdateFoundReason"],
                                 latest.versionString ?: @"none",
                                 [NSBundle.mainBundle objectForInfoDictionaryKey:@"CFBundleVersion"]]);
  [self tell:HOST_UPDATE_CURRENT item:nil];
}

- (void)updater:(SPUUpdater*)updater didAbortWithError:(NSError*)error {
  if (error.code == 1001) return;
  NSError* cause = error.userInfo[NSUnderlyingErrorKey];
  Log([NSString stringWithFormat:@"update failed: %@ %ld, %@%@", error.domain, (long)error.code,
                                 error.localizedDescription,
                                 cause ? [@" " stringByAppendingString:cause.description] : @""]);
  [self tell:error.code == 4007 ? HOST_UPDATE_IDLE : HOST_UPDATE_FAILED item:nil];
}

- (void)updater:(SPUUpdater*)updater didFinishLoadingAppcast:(SUAppcast*)appcast {
  Log([NSString stringWithFormat:@"update feed loaded, %lu items",
                                 (unsigned long)appcast.items.count]);
}

- (void)updater:(SPUUpdater*)updater
    didFinishUpdateCycleForUpdateCheck:(SPUUpdateCheck)updateCheck
                                 error:(NSError*)error {
  NSString* outcome = error ? [NSString stringWithFormat:@"%@ %ld, %@", error.domain,
                                                         (long)error.code,
                                                         error.localizedDescription]
                            : @"no error";
  Log([NSString stringWithFormat:@"update cycle ended: %@", outcome]);
  if (_stage == HOST_UPDATE_CHECKING) [self tell:HOST_UPDATE_IDLE item:nil];
}

- (void)updater:(SPUUpdater*)updater willScheduleUpdateCheckAfterDelay:(NSTimeInterval)delay {
  Log([NSString stringWithFormat:@"update check in %.0f s", delay]);
}

- (void)updater:(SPUUpdater*)updater willInstallUpdate:(SUAppcastItem*)item {
  [self keepNotes:item];
}

- (BOOL)updater:(SPUUpdater*)updater
    shouldPostponeRelaunchForUpdate:(SUAppcastItem*)item
                 untilInvokingBlock:(void (^)(void))installHandler {
  [self keepNotes:item];
  self.relaunch = installHandler;
  self.relaunchVersion = item.versionString;
  if (_stage != HOST_UPDATE_READY) [self tell:HOST_UPDATE_READY item:item];
  [self restartOnceWarm];
  return YES;
}

- (void)restartOnceWarm {
  __block BOOL restarted = NO;
  dispatch_block_t restart = ^{
    if (restarted) return;
    restarted = YES;
    if (self.restart) self.restart();
  };
  [self warm:self.relaunchVersion then:restart];
  dispatch_after(dispatch_time(DISPATCH_TIME_NOW, kInstallWait * NSEC_PER_SEC),
                 dispatch_get_main_queue(), restart);
}

- (BOOL)supportsGentleScheduledUpdateReminders {
  return YES;
}

- (BOOL)standardUserDriverShouldHandleShowingScheduledUpdate:(SUAppcastItem*)update
                                         andInImmediateFocus:(BOOL)immediateFocus {
  return NO;
}

- (void)standardUserDriverWillHandleShowingUpdate:(BOOL)handleShowingUpdate
                                        forUpdate:(SUAppcastItem*)update
                                            state:(SPUUserUpdateState*)state {
  if (handleShowingUpdate) {
    Log([NSString stringWithFormat:@"update %@ shown", update.versionString]);
    return;
  }
  Log([NSString stringWithFormat:@"update %@ in the banner", update.versionString]);
  if (state.stage == SPUUserUpdateStageNotDownloaded) [self tell:HOST_UPDATE_AVAILABLE item:update];
}

- (void)standardUserDriverWillShowModalAlert {
  Log(@"update alert shows");
}

- (void)standardUserDriverDidReceiveUserAttentionForUpdate:(SUAppcastItem*)update {
  Log([NSString stringWithFormat:@"update %@ alert has the keyboard", update.versionString]);
}

- (NSAttributedString*)standardUserDriverWillShowReleaseNotesText:(NSAttributedString*)notes
                                                        forUpdate:(SUAppcastItem*)update
                                         withBundleDisplayVersion:(NSString*)displayVersion
                                                    bundleVersion:(NSString*)version {
  NSString* first = [notes.string componentsSeparatedByString:@"\n"].firstObject;
  Log([NSString stringWithFormat:@"update %@ notes %@", update.versionString, first]);
  return nil;
}

- (void)standardUserDriverWillFinishUpdateSession {
  if (_stage == HOST_UPDATE_AVAILABLE) [self tell:HOST_UPDATE_IDLE item:nil];
}

@end

namespace {
Updates* g_updates;
}

bool host_keep_keychain_key(void) {
  NSString* item = NSBundle.mainBundle.infoDictionary[@"CrProductDirName"];
  if (![item isKindOfClass:NSString.class]) item = nil;
  NSString* name = [NSBundle.mainBundle objectForInfoDictionaryKey:@"CFBundleName"];
  if (name.length == 0) name = item;
  NSString* signature = OwnSignature();
  NSUserDefaults* defaults = NSUserDefaults.standardUserDefaults;
  if (item.length == 0 || !signature || [[defaults stringForKey:kKeySignature] isEqual:signature]) {
    return true;
  }
  auto done = ^{
    [defaults setObject:signature forKey:kKeySignature];
    [defaults removeObjectForKey:kKeyTries];
  };
  NSInteger tries = [[defaults dictionaryForKey:kKeyTries][signature] integerValue];
  for (;;) {
    NSData* key = nil;
    bool stranded = false;
    OSStatus status = ReadKey(item, &key, &stranded);
    if (status == errSecItemNotFound) {
      done();
      return true;
    }
    if (status == errSecSuccess && tries >= kKeyTriesLimit) {
      Log([NSString stringWithFormat:@"the cookie key is left as it is, after %d tries to regrant it",
                                     (int)tries]);
      SecItemDelete((__bridge CFDictionaryRef)KeyItem(item, kSpare));
      done();
      return true;
    }
    if (status == errSecSuccess) {
      [defaults setObject:@{signature : @(++tries)} forKey:kKeyTries];
      OSStatus regranted = Regrant(item, key);
      Log([NSString stringWithFormat:@"the cookie key regranted to %@: %d", signature, (int)regranted]);
      if (regranted == errSecSuccess) {
        done();
        return true;
      }
      status = ReadKey(item, &key, &stranded);
      if (status == errSecSuccess) return true;
    }
    Log([NSString stringWithFormat:@"the cookie key couldn't be read: %d", (int)status]);
    if (HostStaged()) return false;
    NSString* title = [NSString stringWithFormat:@"%@ needs its key in your Keychain", name];
    NSString* message =
        stranded
            ? [NSString stringWithFormat:@"%@ keeps the key to your cookies and saved passwords in "
                                         @"your Keychain. It couldn't put the key back as \"%@ "
                                         @"Safe Storage\", and keeps it as \"%@ Safe Storage "
                                         @"(moving)\" until it can. Without it, websites would "
                                         @"sign you out. Make sure your login keychain is "
                                         @"unlocked in Keychain Access, then try again.",
                                         name, item, item]
            : [NSString stringWithFormat:@"%@ keeps the key to your cookies and saved passwords in "
                                         @"your Keychain, as \"%@ Safe Storage\". Without it, "
                                         @"websites would sign you out. When macOS asks, enter "
                                         @"your password and choose Always Allow.",
                                         name, item];
    CFOptionFlags response = kCFUserNotificationOtherResponse;
    CFUserNotificationDisplayAlert(0, kCFUserNotificationCautionAlertLevel, nullptr, nullptr,
                                   nullptr, (__bridge CFStringRef)title,
                                   (__bridge CFStringRef)message, CFSTR("Try Again"),
                                   CFSTR("Quit"), nullptr, &response);
    if (response != kCFUserNotificationDefaultResponse) return false;
  }
}

int host_carry_keychain_key(const char* from) {
  NSString* item = NSBundle.mainBundle.infoDictionary[@"CrProductDirName"];
  NSString* old = @(from);
  if (![item isKindOfClass:NSString.class] || item.length == 0 || [item isEqual:old]) {
    return HOST_KEY_NONE;
  }
  NSData* key = nil;
  OSStatus status = CopyKey(KeyItem(old), &key);
  if (status == errSecItemNotFound) status = CopyKey(KeyItem(old, kSpare), &key);
  if (status == errSecItemNotFound) return HOST_KEY_NONE;
  if (status != errSecSuccess) {
    Log([NSString stringWithFormat:@"the old cookie key couldn't be read: %d", (int)status]);
    return HOST_KEY_FAILED;
  }
  SecItemDelete((__bridge CFDictionaryRef)KeyItem(item));
  SecItemDelete((__bridge CFDictionaryRef)KeyItem(item, kSpare));
  status = AddKey(KeyItem(item), key);
  if (status == errSecSuccess) status = ReadBack(KeyItem(item), key);
  Log([NSString stringWithFormat:@"the cookie key carried over: %d", (int)status]);
  if (status != errSecSuccess) return HOST_KEY_FAILED;
  NSString* signature = OwnSignature();
  NSUserDefaults* defaults = NSUserDefaults.standardUserDefaults;
  if (signature) [defaults setObject:signature forKey:kKeySignature];
  [defaults removeObjectForKey:kKeyTries];
  return HOST_KEY_CARRIED;
}

bool host_ask_to_try_again(const char* title, const char* message) {
  if (HostStaged()) return false;
  CFOptionFlags response = kCFUserNotificationOtherResponse;
  CFUserNotificationDisplayAlert(0, kCFUserNotificationCautionAlertLevel, nullptr, nullptr, nullptr,
                                 (__bridge CFStringRef) @(title), (__bridge CFStringRef) @(message),
                                 CFSTR("Try Again"), CFSTR("Quit"), nullptr, &response);
  return response == kCFUserNotificationDefaultResponse;
}

bool host_keeps_passkeys(void) {
  SecTaskRef task = SecTaskCreateFromSelf(kCFAllocatorDefault);
  if (!task) return false;
  CFTypeRef value = SecTaskCopyValueForEntitlement(task, CFSTR("keychain-access-groups"), nullptr);
  CFRelease(task);
  NSArray* groups = (__bridge_transfer NSArray*)value;
  if (![groups isKindOfClass:[NSArray class]]) return false;
  for (id group in groups) {
    if ([group isKindOfClass:[NSString class]] && [group hasSuffix:@".webauthn"]) return true;
  }
  return false;
}

bool host_updates_available(void) {
  NSBundle* main = NSBundle.mainBundle;
  NSString* sparkle = [main.privateFrameworksPath stringByAppendingPathComponent:@"Sparkle.framework"];
  return [main objectForInfoDictionaryKey:@"SUFeedURL"] &&
         [main objectForInfoDictionaryKey:@"SUPublicEDKey"] &&
         [NSFileManager.defaultManager fileExistsAtPath:sparkle];
}

bool host_updated_by_store(void) {
  return false;
}

bool host_nightly_build(void) {
  return [[NSBundle.mainBundle objectForInfoDictionaryKey:@"NightlyBuild"] boolValue];
}

bool host_nightly_feed(void) {
  return host_updates_available() && NightlyFeed();
}

void host_follow_nightly(bool nightly) {
  g_follow_nightly = nightly;
}

void host_start_updater(void (*restart)(void), void (*changed)(int stage, const char* version)) {
  if (g_updates || !host_updates_available()) return;
  NSString* path =
      [NSBundle.mainBundle.privateFrameworksPath stringByAppendingPathComponent:@"Sparkle.framework"];
  NSError* error = nil;
  if (![[NSBundle bundleWithPath:path] loadAndReturnError:&error]) {
    Log([NSString stringWithFormat:@"no updates: %@", error.localizedDescription]);
    return;
  }
  [NSUserDefaults.standardUserDefaults setBool:g_automatic forKey:@"SUEnableAutomaticChecks"];
  [NSUserDefaults.standardUserDefaults setBool:g_automatic forKey:@"SUAutomaticallyUpdate"];
  g_updates = [[Updates alloc] init];
  g_updates.changed = changed;
  g_updates.restart = restart;
  g_updates.controller = [[NSClassFromString(@"SPUStandardUpdaterController") alloc]
      initWithStartingUpdater:YES
              updaterDelegate:g_updates
           userDriverDelegate:g_updates];
  Log(@"updater started");
}

void host_check_for_updates(void) {
  [g_updates.controller checkForUpdates:nil];
}

void host_set_automatic_update_checks(bool on) {
  g_automatic = on;
  Log([NSString stringWithFormat:@"update checks automatic %@", on ? @"on" : @"off"]);
  if (!g_updates) return;
  SPUUpdater* updater = g_updates.controller.updater;
  updater.automaticallyChecksForUpdates = on;
  updater.automaticallyDownloadsUpdates = on;
}

void host_check_for_updates_quietly(void) {
  SPUUpdater* updater = g_updates.controller.updater;
  if (updater.sessionInProgress) {
    [g_updates.controller checkForUpdates:nil];
  } else {
    [updater checkForUpdatesInBackground];
  }
}

void host_install_update(void) {
  if (g_updates.relaunch) {
    Log(@"update installs now");
    [g_updates restartOnceWarm];
  } else if (g_updates.installNow) {
    Log(@"update installs now");
    g_updates.installNow();
  }
}

bool host_relaunch_into_update(void) {
  dispatch_block_t relaunch = g_updates.relaunch;
  if (!relaunch) return false;
  g_updates.relaunch = nil;
  Log(@"update relaunches once installed");
  relaunch();
  return true;
}

void host_take_update_notes(void (*notes)(const char* url)) {
  NSUserDefaults* defaults = NSUserDefaults.standardUserDefaults;
  NSDictionary* kept = [defaults dictionaryForKey:kNotes];
  if (![kept[@"version"] isEqual:[NSBundle.mainBundle objectForInfoDictionaryKey:@"CFBundleVersion"]]) {
    return;
  }
  [defaults removeObjectForKey:kNotes];
  NSString* url = kept[@"url"];
  if ([url isKindOfClass:NSString.class]) notes(url.UTF8String);
}

void host_finish_update(void) {}
