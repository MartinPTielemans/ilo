#include "browser_core/platform/system_page.h"

#import <AppKit/AppKit.h>
#import <WebKit/WebKit.h>
#include <dlfcn.h>
#include <objc/message.h>
#include <objc/runtime.h>
#include <stdio.h>

#include <cstdlib>
#include <memory>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "base/apple/owned_objc.h"
#include "base/command_line.h"
#include "base/functional/bind.h"
#include "base/functional/callback.h"
#include "base/logging.h"
#include "base/memory/raw_ptr.h"
#include "base/memory/weak_ptr.h"
#include "base/strings/string_util.h"
#include "base/strings/sys_string_conversions.h"
#include "base/task/single_thread_task_runner.h"
#include "base/time/time.h"
#include "browser_core/checked.h"
#include "components/input/native_web_keyboard_event.h"
#include "media/base/media_switches.h"
#include "net/base/apple/url_conversions.h"
#include "net/base/registry_controlled_domains/registry_controlled_domain.h"
#include "net/cookies/canonical_cookie.h"
#include "net/cookies/cookie_constants.h"
#include "url/gurl.h"
#include "url/origin.h"

namespace browser_core::platform {
class SystemPageMac;
}

namespace {

constexpr char kWebKitPath[] = "/System/Library/Frameworks/WebKit.framework/WebKit";
void* g_webkit = nullptr;

bool LoadWebKit(const char* why) {
  if (!g_webkit) {
    const bool mapped = dlopen(kWebKitPath, RTLD_LAZY | RTLD_LOCAL | RTLD_NOLOAD) != nullptr;
    g_webkit = dlopen(kWebKitPath, RTLD_LAZY | RTLD_LOCAL);
    fprintf(stderr, "browser: system engine loaded for %s%s\n", why,
            mapped ? ", already mapped" : "");
    if (g_webkit) {
      (void)[[NSClassFromString(@"WKWebpagePreferences") alloc] init];
    }
  }
  return g_webkit != nullptr;
}

void* WebKit() {
  return g_webkit;
}

Class WebKitClass(NSString* name) {
  return WebKit() ? NSClassFromString(name) : nil;
}

NSString* WebKitConstant(const char* name) {
  void* symbol = WebKit() ? dlsym(WebKit(), name) : nullptr;
  return symbol ? *static_cast<NSString* __unsafe_unretained*>(symbol) : nil;
}

NSMutableDictionary<NSString*, WKWebsiteDataStore*>* Stores() {
  static NSMutableDictionary<NSString*, WKWebsiteDataStore*>* const stores =
      [NSMutableDictionary dictionary];
  return stores;
}

WKWebsiteDataStore* StoreFor(const browser_core::platform::SystemStore& store) {
  NSString* key = base::SysUTF8ToNSString(store.id);
  if (WKWebsiteDataStore* made = Stores()[key]) {
    return made;
  }
  WKWebsiteDataStore* made = nil;
  id stores = WebKitClass(@"WKWebsiteDataStore");
  if (!store.persistent) {
    made = [stores nonPersistentDataStore];
  } else if (@available(macOS 14, *)) {
    NSUUID* uuid = [[NSUUID alloc] initWithUUIDString:key];
    made = uuid ? [stores dataStoreForIdentifier:uuid] : nil;
  }
  if (made) {
    Stores()[key] = made;
  }
  return made;
}

NSString* SafariName() {
  static NSString* const name = [] {
    NSDictionary* info =
        [NSDictionary dictionaryWithContentsOfFile:@"/Applications/Safari.app/Contents/Info.plist"];
    NSString* version = info[@"CFBundleShortVersionString"] ?: @"26.0";
    return [NSString stringWithFormat:@"Version/%@ Safari/605.1.15", version];
  }();
  return name;
}

WKContentWorld* BrowserWorld() {
  return [WebKitClass(@"WKContentWorld") worldWithName:@"ilo"];
}

WKContentWorld* PageWorld() {
  return [WebKitClass(@"WKContentWorld") pageWorld];
}

bool IsRedirect(WKNavigationAction* action) {
  SEL redirect = NSSelectorFromString(@"_isRedirect");
  return [action respondsToSelector:redirect] &&
         reinterpret_cast<BOOL (*)(id, SEL)>(objc_msgSend)(action, redirect);
}

NSHTTPCookie* WebKitCookie(const net::CanonicalCookie& cookie) {
  NSString* name = base::SysUTF8ToNSString(cookie.Name());
  NSString* value = base::SysUTF8ToNSString(cookie.Value());
  NSString* domain = base::SysUTF8ToNSString(cookie.Domain());
  NSString* path = base::SysUTF8ToNSString(cookie.Path());
  if (!name || !value || !domain || !path) {
    return nil;
  }
  NSMutableDictionary<NSHTTPCookiePropertyKey, id>* properties = [@{
    NSHTTPCookieName : name,
    NSHTTPCookieValue : value,
    NSHTTPCookieDomain : domain,
    NSHTTPCookiePath : path,
  } mutableCopy];
  if (cookie.SecureAttribute()) {
    properties[NSHTTPCookieSecure] = @"TRUE";
  }
  if (cookie.IsHttpOnly()) {
    properties[@"HttpOnly"] = @"TRUE";
  }
  if (cookie.IsPersistent()) {
    properties[NSHTTPCookieExpires] = cookie.ExpiryDate().ToNSDate();
  } else {
    properties[NSHTTPCookieDiscard] = @"TRUE";
  }
  if (cookie.SameSite() == net::CookieSameSite::STRICT_MODE) {
    properties[NSHTTPCookieSameSitePolicy] = NSHTTPCookieSameSiteStrict;
  } else if (cookie.SameSite() == net::CookieSameSite::LAX_MODE) {
    properties[NSHTTPCookieSameSitePolicy] = NSHTTPCookieSameSiteLax;
  }
  return [NSHTTPCookie cookieWithProperties:properties];
}

base::Time CreatedAt(NSHTTPCookie* cookie) {
  id created = cookie.properties[@"Created"];
  return [created isKindOfClass:[NSNumber class]]
             ? base::Time::FromCFAbsoluteTime([created doubleValue])
             : base::Time();
}

std::unique_ptr<net::CanonicalCookie> ChromiumCookie(NSHTTPCookie* cookie) {
  const base::Time now = base::Time::Now();
  const base::Time created = CreatedAt(cookie);
  const base::Time made = created.is_null() || created > now ? now : created;
  const base::Time expiry =
      cookie.expiresDate ? base::Time::FromNSDate(cookie.expiresDate) : base::Time();
  if (!expiry.is_null() && expiry <= now) {
    return nullptr;
  }
  const std::string domain = base::SysNSStringToUTF8(cookie.domain);
  const bool host_only = !domain.starts_with('.');
  const GURL url(std::string(cookie.secure ? "https://" : "http://") +
                 (host_only ? domain : domain.substr(1)) + "/");
  net::CookieSameSite same_site =
      cookie.secure ? net::CookieSameSite::NO_RESTRICTION : net::CookieSameSite::UNSPECIFIED;
  if ([cookie.sameSitePolicy isEqualToString:NSHTTPCookieSameSiteStrict]) {
    same_site = net::CookieSameSite::STRICT_MODE;
  } else if ([cookie.sameSitePolicy isEqualToString:NSHTTPCookieSameSiteLax]) {
    same_site = net::CookieSameSite::LAX_MODE;
  }
  return net::CanonicalCookie::CreateSanitizedCookie(
      url, base::SysNSStringToUTF8(cookie.name), base::SysNSStringToUTF8(cookie.value),
      host_only ? std::string() : domain, base::SysNSStringToUTF8(cookie.path), made, expiry, now,
      cookie.secure, cookie.HTTPOnly, same_site, net::COOKIE_PRIORITY_DEFAULT,
      std::nullopt, nullptr);
}

NSString* StorageScript(const browser_core::platform::StorageByOrigin& storage) {
  NSMutableArray* origins = [NSMutableArray array];
  for (const auto& [origin, items] : storage) {
    NSMutableArray* pairs = [NSMutableArray array];
    for (const auto& [key, value] : items) {
      [pairs addObject:@[ base::SysUTF16ToNSString(key), base::SysUTF16ToNSString(value) ]];
    }
    [origins addObject:@[ base::SysUTF8ToNSString(origin.Serialize()), pairs ]];
  }
  if (![NSJSONSerialization isValidJSONObject:origins]) {
    return nil;
  }
  NSData* json = [NSJSONSerialization dataWithJSONObject:origins options:0 error:nil];
  if (!json) {
    return nil;
  }
  return [NSString
      stringWithFormat:@"(() => {\n"
                        "  const items = new Map(%@).get(location.origin) || [];\n"
                        "  for (const [key, value] of items) {\n"
                        "    try { localStorage.setItem(key, value); } catch (e) {}\n"
                        "  }\n"
                        "})();",
                       [[NSString alloc] initWithData:json encoding:NSUTF8StringEncoding]];
}

NSString* const kReadStorage =
    @"(() => {\n"
     "  const items = [];\n"
     "  for (let i = 0; i < localStorage.length; i++) {\n"
     "    const key = localStorage.key(i);\n"
     "    items.push([key, localStorage.getItem(key)]);\n"
     "  }\n"
     "  return [location.origin, items];\n"
     "})()";

NSString* const kOutputRestricted = @"outputRestricted";

NSString* const kWatchOutput =
    @"(() => {\n"
     "  const handler = window.webkit?.messageHandlers?.outputRestricted;\n"
     "  const keys = window.MediaKeys?.prototype;\n"
     "  if (!handler || !keys) return;\n"
     "  let told = false;\n"
     "  keys.createSession = new Proxy(keys.createSession, {\n"
     "    apply(create, mediaKeys, args) {\n"
     "      const session = Reflect.apply(create, mediaKeys, args);\n"
     "      session.addEventListener('keystatuseschange', () => {\n"
     "        session.keyStatuses.forEach((status) => {\n"
     "          if (status === 'output-restricted' && !told) {\n"
     "            told = true;\n"
     "            handler.postMessage(null);\n"
     "          }\n"
     "        });\n"
     "      });\n"
     "      return session;\n"
     "    },\n"
     "  });\n"
     "})();";

NSString* const kMedia = @"media";

NSString* const kReadMedia =
    @"(() => {\n"
     "  const metadata = navigator.mediaSession?.metadata;\n"
     "  const playing = [...document.querySelectorAll('audio, video')].some((e) => !e.paused);\n"
     "  return [!!metadata, metadata?.title ?? '', metadata?.artist ?? '', playing];\n"
     "})()";

void CallAction(WKWebView* web, NSString* action) {
  NSString* script = [NSString
      stringWithFormat:@"navigator.mediaSession?.callActionHandler?.({action: '%@'}), true",
                       action];
  [web evaluateJavaScript:script inFrame:nil inContentWorld:BrowserWorld() completionHandler:nil];
}

NSString* WatchMediaScript() {
  return [NSString stringWithFormat:@"(() => {\n"
                                     "  const handler = window.webkit?.messageHandlers?.%@;\n"
                                     "  if (!handler) return;\n"
                                     "  const post = () => handler.postMessage(%@);\n"
                                     "  for (const type of ['play', 'playing', 'pause', 'emptied', "
                                     "'ended']) {\n"
                                     "    document.addEventListener(type, post, true);\n"
                                     "  }\n"
                                     "})();",
                                    kMedia, kReadMedia];
}

constexpr int64_t kStorageWaitSeconds = 2;

NSArray<NSString*>* MediaKeys() {
  return @[ @"_isPlayingAudio", @"_hasActiveNowPlayingSession" ];
}

NSArray<NSString*>* ObservedKeys(WKWebView* web) {
  NSMutableArray<NSString*>* keys = [@[
    @"URL", @"title", @"loading", @"canGoBack", @"canGoForward", @"hasOnlySecureContent"
  ] mutableCopy];
  for (NSString* key in MediaKeys()) {
    if ([web respondsToSelector:NSSelectorFromString(key)]) {
      [keys addObject:key];
    }
  }
  return keys;
}

std::optional<std::vector<uint8_t>> SrgbPng(NSImage* image) {
  CGImageRef pixels = [image CGImageForProposedRect:nullptr context:nil hints:nil];
  if (!pixels) {
    return std::nullopt;
  }
  NSBitmapImageRep* bitmap = [[NSBitmapImageRep alloc] initWithCGImage:pixels];
  bitmap = [bitmap bitmapImageRepByConvertingToColorSpace:NSColorSpace.sRGBColorSpace
                                          renderingIntent:NSColorRenderingIntentDefault] ?: bitmap;
  NSData* png = [bitmap representationUsingType:NSBitmapImageFileTypePNG properties:@{}];
  if (!png.length) {
    return std::nullopt;
  }
  const uint8_t* bytes = static_cast<const uint8_t*>(png.bytes);
  return std::vector<uint8_t>(bytes, bytes + png.length);
}

}

@interface BrowserCoreSystemPageView : NSView {
 @public
  browser_core::platform::SystemPageMac* _owner;
}
- (BOOL)keepsEscapeFromPage:(NSEvent*)event;
@end

@interface BrowserCorePageEndView : NSView {
 @public
  browser_core::platform::SystemPageMac* _owner;
}
@end

@interface BrowserCoreWebKitDelegate
    : NSObject <WKNavigationDelegate, WKUIDelegate, WKScriptMessageHandler> {
 @public
  browser_core::platform::SystemPageMac* _owner;
}
@end

namespace {

using KeyDown = void (*)(id, SEL, NSEvent*);
KeyDown g_web_key_down = nullptr;

void PageKeyDown(NSView* web, SEL selector, NSEvent* event) {
  NSView* holder = web.superview;
  if ([holder isKindOfClass:[BrowserCoreSystemPageView class]] &&
      [static_cast<BrowserCoreSystemPageView*>(holder) keepsEscapeFromPage:event]) {
    return;
  }
  g_web_key_down(web, selector, event);
}

Class PageWebViewClass() {
  static Class const page_class = []() -> Class {
    Class web = WebKitClass(@"WKWebView");
    Class page = web ? objc_allocateClassPair(web, "BrowserCoreWebView", 0) : Nil;
    if (!page) {
      return web;
    }
    g_web_key_down =
        reinterpret_cast<KeyDown>(class_getMethodImplementation(web, @selector(keyDown:)));
    class_addMethod(page, @selector(keyDown:), reinterpret_cast<IMP>(PageKeyDown), "v@:@");
    objc_registerClassPair(page);
    return page;
  }();
  return page_class;
}

}

namespace browser_core::platform {

class SystemPageMac : public SystemPage {
 public:
  SystemPageMac(WKWebsiteDataStore* store, const GURL& url, Delegate* delegate)
      : delegate_(delegate), first_url_(url) {
    WKWebViewConfiguration* config = [[WebKitClass(@"WKWebViewConfiguration") alloc] init];
    config.websiteDataStore = store;
    config.applicationNameForUserAgent = SafariName();
    config.preferences.elementFullscreenEnabled = YES;
    config.preferences.fraudulentWebsiteWarningEnabled = NO;
    web_ = [[PageWebViewClass() alloc] initWithFrame:NSZeroRect configuration:config];
    web_.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
    web_.allowsMagnification = YES;
    if (@available(macOS 13.3, *)) {
      web_.inspectable = YES;
    }
    if (base::CommandLine::ForCurrentProcess()->HasSwitch(switches::kMuteAudio)) {
      SetMuted(true);
    }
    delegates_ = [[BrowserCoreWebKitDelegate alloc] init];
    delegates_->_owner = this;
    web_.navigationDelegate = delegates_;
    web_.UIDelegate = delegates_;
    SetIconDelegate(delegates_);
    [web_.configuration.userContentController addScriptMessageHandler:delegates_
                                                          contentWorld:PageWorld()
                                                                  name:kOutputRestricted];
    [web_.configuration.userContentController addScriptMessageHandler:delegates_
                                                          contentWorld:BrowserWorld()
                                                                  name:kMedia];
    Watch();
    view_ = [[BrowserCoreSystemPageView alloc] initWithFrame:NSZeroRect];
    view_->_owner = this;
    web_.frame = view_.bounds;
    [view_ addSubview:web_];
    before_ = [[BrowserCorePageEndView alloc] initWithFrame:NSZeroRect];
    after_ = [[BrowserCorePageEndView alloc] initWithFrame:NSZeroRect];
    before_->_owner = after_->_owner = this;
    [view_ addSubview:before_];
    [view_ addSubview:after_];
    before_.nextKeyView = web_;
    web_.nextKeyView = after_;
    for (NSString* key in ObservedKeys(web_)) {
      [web_ addObserver:delegates_ forKeyPath:key options:0 context:nullptr];
    }
  }

  ~SystemPageMac() override {
    for (NSString* key in ObservedKeys(web_)) {
      [web_ removeObserver:delegates_ forKeyPath:key];
    }
    web_.navigationDelegate = nil;
    web_.UIDelegate = nil;
    SetIconDelegate(nil);
    ForgetIcons();
    [web_.configuration.userContentController
        removeScriptMessageHandlerForName:kOutputRestricted
                             contentWorld:PageWorld()];
    [web_.configuration.userContentController removeScriptMessageHandlerForName:kMedia
                                                                    contentWorld:BrowserWorld()];
    delegates_->_owner = nullptr;
    view_->_owner = nullptr;
    before_->_owner = after_->_owner = nullptr;
    [web_ closeAllMediaPresentationsWithCompletionHandler:^{
    }];
    [web_ stopLoading];
    [web_ removeFromSuperview];
    [view_ removeFromSuperview];
    WKWebView* web = web_;
    BrowserCoreSystemPageView* view = view_;
    BrowserCoreWebKitDelegate* delegates = delegates_;
    NSArray<NSView*>* ends = @[ before_, after_ ];
    dispatch_async(dispatch_get_main_queue(), ^{
      [web self];
      [view self];
      [delegates self];
      [ends self];
    });
  }

  gfx::NativeView view() override { return gfx::NativeView(view_); }

  void Focus() override {
    NSWindow* window = view_.window;
    if (window && web_.window == window) {
      [window makeFirstResponder:web_];
    }
  }

  void FocusEnd(bool last) override {
    NSWindow* window = view_.window;
    if (!window || web_.window != window) {
      return;
    }
    if (Focused()) {
      [window makeFirstResponder:nil];
    }
    if (last) {
      [window selectKeyViewPrecedingView:after_];
    } else {
      [window selectKeyViewFollowingView:before_];
    }
  }

  void Start(StorageByOrigin storage) override {
    if (started_) {
      return;
    }
    started_ = true;
    if (NSString* source = storage.empty() ? nil : StorageScript(storage)) {
      WKUserScript* script = [[WebKitClass(@"WKUserScript") alloc]
            initWithSource:source
             injectionTime:WKUserScriptInjectionTimeAtDocumentStart
          forMainFrameOnly:NO
            inContentWorld:BrowserWorld()];
      [web_.configuration.userContentController addUserScript:script];
      seeding_ = true;
    }
    Load(first_url_);
  }

  void GetStorage(base::OnceCallback<void(url::Origin, StorageItems)> done) override {
    __block base::OnceCallback<void(url::Origin, StorageItems)> then = std::move(done);
    [web_ evaluateJavaScript:kReadStorage
                     inFrame:nil
              inContentWorld:BrowserWorld()
           completionHandler:^(id result, NSError* error) {
             if (!then) {
               return;
             }
             NSArray* answer = [result isKindOfClass:[NSArray class]] ? result : nil;
             NSString* origin = answer.count == 2 && [answer[0] isKindOfClass:[NSString class]]
                                    ? answer[0]
                                    : nil;
             NSArray* pairs = origin && [answer[1] isKindOfClass:[NSArray class]] ? answer[1] : nil;
             StorageItems items;
             for (NSArray* pair in pairs) {
               if ([pair isKindOfClass:[NSArray class]] && pair.count == 2 &&
                   [pair[0] isKindOfClass:[NSString class]] &&
                   [pair[1] isKindOfClass:[NSString class]]) {
                 items[base::SysNSStringToUTF16(pair[0])] = base::SysNSStringToUTF16(pair[1]);
               }
             }
             std::move(then).Run(
                 url::Origin::Create(GURL(base::SysNSStringToUTF8(origin ?: @""))),
                 std::move(items));
           }];
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, kStorageWaitSeconds * NSEC_PER_SEC),
                   dispatch_get_main_queue(), ^{
                     if (then) {
                       std::move(then).Run(url::Origin(), StorageItems());
                     }
                   });
  }

  void Snapshot(base::OnceCallback<void(std::optional<std::vector<uint8_t>>)> done) override {
    __block base::OnceCallback<void(std::optional<std::vector<uint8_t>>)> then = std::move(done);
    [web_ takeSnapshotWithConfiguration:nil
                      completionHandler:^(NSImage* image, NSError* error) {
                        std::move(then).Run(image ? SrgbPng(image) : std::nullopt);
                      }];
  }

  GURL url() override { return web_.URL ? net::GURLWithNSURL(web_.URL) : first_url_; }
  std::u16string title() override { return base::SysNSStringToUTF16(web_.title ?: @""); }
  bool loading() override { return !started_ || web_.loading; }
  bool can_go_back() override { return web_.canGoBack; }
  bool can_go_forward() override { return web_.canGoForward; }
  bool secure() override {
    return [web_.URL.scheme isEqualToString:@"https"] && web_.hasOnlySecureContent;
  }
  bool audible() override {
    SEL playing = NSSelectorFromString(@"_isPlayingAudio");
    return [web_ respondsToSelector:playing] &&
           reinterpret_cast<BOOL (*)(id, SEL)>(objc_msgSend)(web_, playing);
  }
  bool muted() override { return muted_; }
  SystemMedia media() override {
    SystemMedia now = media_;
    now.playing = audible() || element_playing_;
    now.has = now.has || now.playing;
    return now;
  }

  void Load(const GURL& url) override {
    if (!started_) {
      first_url_ = url;
      return;
    }
    if (NSURL* page = net::NSURLWithGURL(url)) {
      [web_ loadRequest:[NSURLRequest requestWithURL:page]];
    }
  }
  void GoBack() override { [web_ goBack]; }
  void GoForward() override { [web_ goForward]; }
  void Reload(bool bypass_cache) override {
    if (bypass_cache) {
      [web_ reloadFromOrigin];
    } else {
      [web_ reload];
    }
  }
  void Stop() override { [web_ stopLoading]; }

  void SetMuted(bool muted) override {
    SEL mute = NSSelectorFromString(@"_setPageMuted:");
    if (![web_ respondsToSelector:mute]) {
      return;
    }
    reinterpret_cast<void (*)(id, SEL, NSUInteger)>(objc_msgSend)(web_, mute, muted ? 1 : 0);
    muted_ = muted;
    delegate_->SystemPageChanged();
  }

  void Media(MediaAction action) override {
    switch (action) {
      case MediaAction::kPlay:
        Play();
        break;
      case MediaAction::kPause:
        Pause();
        break;
      case MediaAction::kNext:
        CallAction(web_, @"nexttrack");
        break;
      case MediaAction::kPrevious:
        CallAction(web_, @"previoustrack");
        break;
    }
  }

  void Changed() { delegate_->SystemPageChanged(); }
  void Committed() {
    media_ = SystemMedia();
    element_playing_ = false;
    Soon(base::BindOnce(&Delegate::SystemPageCommitted));
  }

  void MediaChanged() {
    base::WeakPtr<SystemPageMac> page = weak_factory_.GetWeakPtr();
    [web_ evaluateJavaScript:kReadMedia
                     inFrame:nil
              inContentWorld:BrowserWorld()
           completionHandler:^(id result, NSError* error) {
             if (page) {
               page->TookMedia(result);
             }
           }];
  }

  void TookMedia(id result) {
    NSArray* read = [result isKindOfClass:[NSArray class]] ? result : nil;
    if (read.count != 4 || ![read[0] isKindOfClass:[NSNumber class]] ||
        ![read[1] isKindOfClass:[NSString class]] || ![read[2] isKindOfClass:[NSString class]] ||
        ![read[3] isKindOfClass:[NSNumber class]]) {
      return;
    }
    const SystemMedia before = media();
    media_.named = [read[0] boolValue];
    media_.title = base::SysNSStringToUTF16(read[1]);
    media_.artist = base::SysNSStringToUTF16(read[2]);
    element_playing_ = [read[3] boolValue];
    media_.has = media().has;
    const SystemMedia now = media();
    if (now.has != before.has || now.playing != before.playing || now.named != before.named ||
        now.title != before.title || now.artist != before.artist) {
      delegate_->SystemPageChanged();
    }
  }
  void Loaded() {
    Seeded();
    Soon(base::BindOnce(&Delegate::SystemPageLoaded));
  }
  void Seeded() {
    if (seeding_) {
      seeding_ = false;
      [web_.configuration.userContentController removeAllUserScripts];
      Watch();
    }
  }
  void OutputRestricted() { Soon(base::BindOnce(&Delegate::SystemPageOutputRestricted)); }
  void Open(const GURL& url) {
    Soon(base::BindOnce([](const GURL& url, Delegate* delegate) { delegate->SystemPageOpen(url); },
                        url));
  }
  void ClickedSoon() { Soon(base::BindOnce(&Delegate::SystemPageClicked)); }

  bool Navigates(const GURL& url, bool link) {
    const GURL from = net::GURLWithNSURL(web_.URL);
    link_from_ = link ? from : GURL();
    if (!link || SameSite(url, from)) {
      return true;
    }
    Leave(url);
    return false;
  }

  bool Lands(const GURL& url) {
    const GURL from = std::exchange(link_from_, GURL());
    if (!from.is_valid() || !url.SchemeIsHTTPOrHTTPS() || SameSite(url, from)) {
      return true;
    }
    Leave(url);
    return false;
  }

  bool Key(NSEvent* event, bool before_page) {
    const input::NativeWebKeyboardEvent key{base::apple::OwnedNSEvent(event)};
    return delegate_->SystemPageKey(key, before_page, web_.inputContext != nil);
  }

  bool Composing() {
    return [web_ respondsToSelector:@selector(hasMarkedText)] &&
           [static_cast<id>(web_) hasMarkedText];
  }

  bool Focused() {
    NSResponder* responder = view_.window.firstResponder;
    return [responder isKindOfClass:[NSView class]] &&
           [static_cast<NSView*>(responder) isDescendantOf:web_];
  }

  bool Holds() { return web_.superview == view_; }

  void EndReached(BrowserCorePageEndView* end, NSSelectionDirection direction) {
    const bool before = end == before_;
    base::WeakPtr<SystemPageMac> page = weak_factory_.GetWeakPtr();
    CFRunLoopPerformBlock(CFRunLoopGetMain(), kCFRunLoopCommonModes, ^{
      if (page) {
        page->PassOn(before, direction);
      }
    });
    CFRunLoopWakeUp(CFRunLoopGetMain());
  }

  void Gone() {
    if (Checked()) {
      LOG(ERROR) << "browser: system page gone at " << url().spec();
    }
    [web_ reload];
  }

 private:
  static bool SameSite(const GURL& a, const GURL& b) {
    return net::registry_controlled_domains::SameDomainOrHost(
        a, b, net::registry_controlled_domains::INCLUDE_PRIVATE_REGISTRIES);
  }

  void Watch() {
    WKUserScript* output = [[WebKitClass(@"WKUserScript") alloc]
          initWithSource:kWatchOutput
           injectionTime:WKUserScriptInjectionTimeAtDocumentStart
        forMainFrameOnly:NO
          inContentWorld:PageWorld()];
    [web_.configuration.userContentController addUserScript:output];
    WKUserScript* media = [[WebKitClass(@"WKUserScript") alloc]
          initWithSource:WatchMediaScript()
           injectionTime:WKUserScriptInjectionTimeAtDocumentStart
        forMainFrameOnly:YES
          inContentWorld:BrowserWorld()];
    [web_.configuration.userContentController addUserScript:media];
  }

  void TryWebKit(NSString* name, dispatch_block_t otherwise) {
    SEL selector = NSSelectorFromString(name);
    if (![web_ respondsToSelector:selector]) {
      otherwise();
      return;
    }
    void (^done)(BOOL) = ^(BOOL did) {
      if (!did) {
        otherwise();
      }
    };
    reinterpret_cast<void (*)(id, SEL, id)>(objc_msgSend)(web_, selector, done);
  }

  void Pause() {
    WKWebView* web = web_;
    TryWebKit(@"_pauseNowPlayingMediaSession:", ^{
      [web pauseAllMediaPlaybackWithCompletionHandler:nil];
    });
  }

  void Play() {
    WKWebView* web = web_;
    TryWebKit(@"_playPredominantOrNowPlayingMediaSession:", ^{
      CallAction(web, @"play");
    });
  }

  void PassOn(bool before, NSSelectionDirection direction) {
    NSWindow* window = view_.window;
    if (!window || window.firstResponder != (before ? before_ : after_)) {
      return;
    }
    if (direction == NSDirectSelection) {
      [window makeFirstResponder:web_];
      return;
    }
    if (before == (direction == NSSelectingPrevious)) {
      if (!delegate_->SystemPageFocusLeft(before) ||
          window.firstResponder == (before ? before_ : after_)) {
        FocusEnd(before);
      }
      return;
    }
    FocusEnd(!before);
  }

  void Leave(const GURL& url) {
    Soon(base::BindOnce([](const GURL& url, Delegate* delegate) { delegate->SystemPageLeft(url); },
                        url));
  }

  void Soon(base::OnceCallback<void(Delegate*)> call) {
    base::SingleThreadTaskRunner::GetCurrentDefault()->PostTask(
        FROM_HERE, base::BindOnce(
                       [](base::WeakPtr<SystemPageMac> page,
                          base::OnceCallback<void(Delegate*)> call) {
                         if (page) {
                           std::move(call).Run(page->delegate_.get());
                         }
                       },
                       weak_factory_.GetWeakPtr(), std::move(call)));
  }

  void SetIconDelegate(id delegate) {
    SEL set = NSSelectorFromString(@"_setIconLoadingDelegate:");
    if ([web_ respondsToSelector:set]) {
      reinterpret_cast<void (*)(id, SEL, id)>(objc_msgSend)(web_, set, delegate);
    }
  }

  void ForgetIcons() {
    for (IconOffer& offer : icon_offers_) {
      offer.answer(nil);
    }
    icon_offers_.clear();
  }

 public:
  void IconsGone() {
    ForgetIcons();
    ++icon_document_;
    icon_offered_ = false;
  }

  void IconOffered(id parameters, void (^answer)(void (^)(NSData*))) {
    id url = IconParameter(parameters, @"url");
    id type = IconParameter(parameters, @"iconType");
    id mime = IconParameter(parameters, @"mimeType");
    id size = IconParameter(parameters, @"size");
    const bool svg = ([mime isKindOfClass:[NSString class]] &&
                      [static_cast<NSString*>(mime) containsString:@"svg"]) ||
                     ([url isKindOfClass:[NSURL class]] &&
                      [[static_cast<NSURL*>(url).pathExtension lowercaseString] isEqual:@"svg"]);
    if (![url isKindOfClass:[NSURL class]] || ![type isKindOfClass:[NSNumber class]] ||
        [static_cast<NSNumber*>(type) integerValue] != 0 || svg) {
      answer(nil);
      return;
    }
    const int declared =
        [size isKindOfClass:[NSNumber class]] ? [static_cast<NSNumber*>(size) intValue] : 16;
    icon_offered_ = true;
    icon_offers_.push_back({net::GURLWithNSURL(url), std::abs(declared - 32), answer});
    if (icon_offers_.size() == 1) {
      base::SingleThreadTaskRunner::GetCurrentDefault()->PostTask(
          FROM_HERE, base::BindOnce(&SystemPageMac::LoadIcon, weak_factory_.GetWeakPtr()));
    }
  }

  void IconsDone() {
    if (!icon_offered_) {
      icon_offered_ = true;
      TellIcon(GURL(), {});
    }
  }

 private:
  struct IconOffer {
    GURL url;
    int distance;
    void (^__strong answer)(void (^)(NSData*));
  };

  static id IconParameter(id parameters, NSString* name) {
    return [parameters respondsToSelector:NSSelectorFromString(name)]
               ? [parameters valueForKey:name]
               : nil;
  }

  void LoadIcon() {
    if (icon_offers_.empty()) {
      return;
    }
    std::vector<IconOffer> offers = std::move(icon_offers_);
    icon_offers_.clear();
    size_t best = 0;
    for (size_t i = 1; i < offers.size(); ++i) {
      if (offers[i].distance < offers[best].distance) {
        best = i;
      }
    }
    for (size_t i = 0; i < offers.size(); ++i) {
      if (i != best) {
        offers[i].answer(nil);
      }
    }
    base::WeakPtr<SystemPageMac> page = weak_factory_.GetWeakPtr();
    const int document = icon_document_;
    const GURL url = offers[best].url;
    offers[best].answer(^(NSData* data) {
      if (!page || page->icon_document_ != document) {
        return;
      }
      constexpr NSUInteger kMaxIconBytes = 1024 * 1024;
      if (!data.length || data.length > kMaxIconBytes) {
        page->TellIcon(url, {});
        return;
      }
      const uint8_t* bytes = static_cast<const uint8_t*>(data.bytes);
      page->TellIcon(url, std::vector<uint8_t>(bytes, bytes + data.length));
    });
  }

  void TellIcon(const GURL& url, std::vector<uint8_t> bytes) {
    Soon(base::BindOnce(
        [](const GURL& url, std::vector<uint8_t> bytes, Delegate* delegate) {
          delegate->SystemPageIcon(url, std::move(bytes));
        },
        url, std::move(bytes)));
  }

  const raw_ptr<Delegate> delegate_;
  WKWebView* __strong web_;
  BrowserCoreSystemPageView* __strong view_;
  BrowserCorePageEndView* __strong before_;
  BrowserCorePageEndView* __strong after_;
  BrowserCoreWebKitDelegate* __strong delegates_;
  GURL first_url_;
  bool started_ = false;
  std::vector<IconOffer> icon_offers_;
  int icon_document_ = 0;
  bool icon_offered_ = false;
  bool seeding_ = false;
  GURL link_from_;
  bool muted_ = false;
  SystemMedia media_;
  bool element_playing_ = false;
  base::WeakPtrFactory<SystemPageMac> weak_factory_{this};
};

}

@implementation BrowserCoreSystemPageView {
  BOOL _sent;
  NSTimeInterval _sentTime;
  unsigned short _sentKey;
  NSEventModifierFlags _sentFlags;
  NSTimeInterval _lastClick;
}

- (BOOL)isFlipped {
  return YES;
}

- (BOOL)performKeyEquivalent:(NSEvent*)event {
  if (!_owner || event.type != NSEventTypeKeyDown || !_owner->Focused()) {
    return [super performKeyEquivalent:event];
  }
  const NSEventModifierFlags flags =
      event.modifierFlags & NSEventModifierFlagDeviceIndependentFlagsMask;
  const bool unkept = _sent && event.timestamp == _sentTime && event.keyCode == _sentKey &&
                      flags == _sentFlags;
  _sent = NO;
  if (_owner->Key(event, !unkept)) {
    return YES;
  }
  if (unkept) {
    return NO;
  }
  _sent = YES;
  _sentTime = event.timestamp;
  _sentKey = event.keyCode;
  _sentFlags = flags;
  return [super performKeyEquivalent:event];
}

- (BOOL)keepsEscapeFromPage:(NSEvent*)event {
  constexpr unsigned short kEscape = 0x35;
  const NSEventModifierFlags chord =
      NSEventModifierFlagCommand | NSEventModifierFlagControl | NSEventModifierFlagOption;
  return _owner && event.keyCode == kEscape && !(event.modifierFlags & chord) &&
         _owner->Focused() && !_owner->Composing() && _owner->Key(event, true);
}

- (NSView*)hitTest:(NSPoint)point {
  NSView* hit = [super hitTest:point];
  NSEvent* event = NSApp.currentEvent;
  if (_owner && hit && event.type == NSEventTypeLeftMouseDown && event.window == self.window &&
      event.timestamp != _lastClick) {
    _lastClick = event.timestamp;
    _owner->ClickedSoon();
  }
  return hit;
}

@end

@implementation BrowserCorePageEndView

- (BOOL)acceptsFirstResponder {
  return _owner && _owner->Holds();
}

- (BOOL)canBecomeKeyView {
  return _owner && _owner->Holds();
}

- (BOOL)becomeFirstResponder {
  if (_owner) {
    _owner->EndReached(self, self.window.keyViewSelectionDirection);
  }
  return YES;
}

- (BOOL)isAccessibilityElement {
  return NO;
}

- (NSView*)hitTest:(NSPoint)point {
  return nil;
}

@end

@implementation BrowserCoreWebKitDelegate

- (void)observeValueForKeyPath:(NSString*)keyPath
                      ofObject:(id)object
                        change:(NSDictionary*)change
                       context:(void*)context {
  if (!_owner) {
    return;
  }
  _owner->Changed();
  if ([MediaKeys() containsObject:keyPath]) {
    _owner->MediaChanged();
  }
}

- (void)webView:(WKWebView*)web
    decidePolicyForNavigationAction:(WKNavigationAction*)action
                    decisionHandler:(void (^)(WKNavigationActionPolicy))decide {
  const GURL url = net::GURLWithNSURL(action.request.URL);
  if (!_owner || !action.targetFrame.mainFrame) {
    decide(WKNavigationActionPolicyAllow);
    return;
  }
  if (action.shouldPerformDownload ||
      !(url.SchemeIsHTTPOrHTTPS() || url.SchemeIs("about") || url.SchemeIs("blob"))) {
    if (browser_core::Checked()) {
      LOG(WARNING) << "browser: system page refused " << url.possibly_invalid_spec();
    }
    decide(WKNavigationActionPolicyCancel);
    return;
  }
  if (IsRedirect(action)) {
    decide(WKNavigationActionPolicyAllow);
    return;
  }
  if (!_owner->Navigates(url, action.navigationType == WKNavigationTypeLinkActivated)) {
    decide(WKNavigationActionPolicyCancel);
    return;
  }
  decide(WKNavigationActionPolicyAllow);
}

- (void)webView:(WKWebView*)web
    decidePolicyForNavigationResponse:(WKNavigationResponse*)response
                      decisionHandler:(void (^)(WKNavigationResponsePolicy))decide {
  if (_owner && response.forMainFrame &&
      !_owner->Lands(net::GURLWithNSURL(response.response.URL))) {
    decide(WKNavigationResponsePolicyCancel);
    return;
  }
  if (response.forMainFrame && !response.canShowMIMEType) {
    if (browser_core::Checked()) {
      LOG(WARNING) << "browser: system page refused a download of "
                   << net::GURLWithNSURL(response.response.URL).possibly_invalid_spec();
    }
    decide(WKNavigationResponsePolicyCancel);
    return;
  }
  decide(WKNavigationResponsePolicyAllow);
}

- (void)webView:(WKWebView*)web didCommitNavigation:(WKNavigation*)navigation {
  if (_owner) {
    _owner->IconsGone();
    _owner->Committed();
  }
}

- (void)webView:(WKWebView*)web
    shouldLoadIconWithParameters:(id)parameters
               completionHandler:(void (^)(void (^)(NSData*)))completionHandler {
  if (!_owner) {
    completionHandler(nil);
    return;
  }
  _owner->IconOffered(parameters, completionHandler);
}

- (void)webView:(WKWebView*)web didFinishNavigation:(WKNavigation*)navigation {
  if (_owner) {
    _owner->Loaded();
    _owner->IconsDone();
  }
}

- (void)webView:(WKWebView*)web
    didFailNavigation:(WKNavigation*)navigation
            withError:(NSError*)error {
  if (_owner) {
    _owner->Seeded();
    _owner->IconsDone();
  }
}

- (void)webViewWebContentProcessDidTerminate:(WKWebView*)web {
  if (_owner) {
    _owner->Gone();
  }
}

- (WKWebView*)webView:(WKWebView*)web
    createWebViewWithConfiguration:(WKWebViewConfiguration*)config
               forNavigationAction:(WKNavigationAction*)action
                    windowFeatures:(WKWindowFeatures*)features {
  const GURL url = net::GURLWithNSURL(action.request.URL);
  if (_owner && url.SchemeIsHTTPOrHTTPS()) {
    _owner->Open(url);
  }
  return nil;
}

- (void)userContentController:(WKUserContentController*)controller
      didReceiveScriptMessage:(WKScriptMessage*)message {
  if (!_owner) {
    return;
  }
  if ([message.name isEqualToString:kOutputRestricted]) {
    _owner->OutputRestricted();
  } else if ([message.name isEqualToString:kMedia]) {
    _owner->TookMedia(message.body);
  }
}

- (void)webView:(WKWebView*)web
    requestMediaCapturePermissionForOrigin:(WKSecurityOrigin*)origin
                          initiatedByFrame:(WKFrameInfo*)frame
                                      type:(WKMediaCaptureType)type
                           decisionHandler:(void (^)(WKPermissionDecision))decide {
  decide(WKPermissionDecisionDeny);
}

- (void)webView:(WKWebView*)web
    runOpenPanelWithParameters:(WKOpenPanelParameters*)parameters
              initiatedByFrame:(WKFrameInfo*)frame
             completionHandler:(void (^)(NSArray<NSURL*>*))done {
  done(nil);
}

@end

namespace browser_core::platform {

bool SystemPage::Available() {
  if (@available(macOS 14, *)) {
    return true;
  }
  return false;
}

std::unique_ptr<SystemPage> SystemPage::Create(const SystemStore& store,
                                               const GURL& url,
                                               Delegate* delegate) {
  if (!Available() || !LoadWebKit("a page") || !WebKitClass(@"WKWebView")) {
    return nullptr;
  }
  WKWebsiteDataStore* data = StoreFor(store);
  return data ? std::make_unique<SystemPageMac>(data, url, delegate) : nullptr;
}

void SystemPage::DeleteStore(const std::string& id, base::OnceCallback<void(bool)> done) {
  NSString* key = base::SysUTF8ToNSString(id);
  NSUUID* uuid = [[NSUUID alloc] initWithUUIDString:key];
  if (!uuid || !Available() || !LoadWebKit("deleting a profile's store")) {
    std::move(done).Run(false);
    return;
  }
  [Stores() removeObjectForKey:key];
  if (@available(macOS 14, *)) {
    __block base::OnceCallback<void(bool)> then = std::move(done);
    [WebKitClass(@"WKWebsiteDataStore")
        removeDataStoreForIdentifier:uuid
                   completionHandler:^(NSError* error) {
                     if (error) {
                       fprintf(stderr, "browser: system store not deleted: %s\n",
                               base::SysNSStringToUTF8(error.localizedDescription).c_str());
                     } else {
                       fprintf(stderr, "browser: system store deleted\n");
                     }
                     std::move(then).Run(!error);
                   }];
  }
}

void SystemPage::ListStores(base::OnceCallback<void(std::vector<std::string>)> done) {
  if (!Available() || !LoadWebKit("listing the profiles' stores")) {
    std::move(done).Run({});
    return;
  }
  if (@available(macOS 14, *)) {
    __block base::OnceCallback<void(std::vector<std::string>)> then = std::move(done);
    [WebKitClass(@"WKWebsiteDataStore") fetchAllDataStoreIdentifiers:^(NSArray<NSUUID*>* ids) {
      std::vector<std::string> listed;
      for (NSUUID* each in ids) {
        listed.push_back(base::ToLowerASCII(base::SysNSStringToUTF8(each.UUIDString)));
      }
      std::move(then).Run(std::move(listed));
    }];
  }
}

void SystemPage::ReleaseStore(const std::string& id) {
  [Stores() removeObjectForKey:base::SysUTF8ToNSString(id)];
}

namespace {

NSSet<NSString*>* WebKitTypes(SiteData what) {
  switch (what) {
    case SiteData::kCookies:
      return [NSSet setWithObjects:WebKitConstant("WKWebsiteDataTypeCookies"), nil];
    case SiteData::kCache:
      return [NSSet setWithObjects:WebKitConstant("WKWebsiteDataTypeDiskCache"),
                                   WebKitConstant("WKWebsiteDataTypeMemoryCache"), nil];
    case SiteData::kAll:
      return [WebKitClass(@"WKWebsiteDataStore") allWebsiteDataTypes];
  }
  return nil;
}

}

void SystemPage::WriteStores(base::OnceCallback<void(StoresWritten)> done) {
  WKWebsiteDataStore* kept = nil;
  for (WKWebsiteDataStore* each in Stores().objectEnumerator) {
    if (each.persistent) {
      kept = each;
      break;
    }
  }
  if (!kept) {
    std::move(done).Run(StoresWritten::kNone);
    return;
  }
  SEL prepare = NSSelectorFromString(@"_sendNetworkProcessPrepareToSuspend:");
  if (![kept respondsToSelector:prepare]) {
    std::move(done).Run(StoresWritten::kNoWay);
    return;
  }
  __block base::OnceCallback<void(StoresWritten)> then = std::move(done);
  reinterpret_cast<void (*)(id, SEL, id)>(objc_msgSend)(kept, prepare, ^{
    std::move(then).Run(StoresWritten::kWritten);
  });
}

void SystemPage::ClearSite(const SystemStore& store,
                           const std::string& domain,
                           SiteData what,
                           base::OnceClosure done) {
  WKWebsiteDataStore* data =
      Available() && LoadWebKit("clearing a site") ? StoreFor(store) : nil;
  NSSet<NSString*>* types = data ? WebKitTypes(what) : nil;
  if (!data || types.count == 0) {
    std::move(done).Run();
    return;
  }
  __block base::OnceClosure then = std::move(done);
  NSString* site = base::SysUTF8ToNSString(domain);
  [data fetchDataRecordsOfTypes:types
              completionHandler:^(NSArray<WKWebsiteDataRecord*>* records) {
                NSMutableArray<WKWebsiteDataRecord*>* of_site = [NSMutableArray array];
                for (WKWebsiteDataRecord* record in records) {
                  if ([record.displayName isEqualToString:site]) {
                    [of_site addObject:record];
                  }
                }
                [data removeDataOfTypes:types
                         forDataRecords:of_site
                      completionHandler:^{
                        std::move(then).Run();
                      }];
              }];
}

void SystemPage::ClearSince(const SystemStore& store,
                            base::Time begin,
                            SiteData what,
                            base::OnceClosure done) {
  WKWebsiteDataStore* data =
      Available() && LoadWebKit("clearing browsing data") ? StoreFor(store) : nil;
  NSSet<NSString*>* types = data ? WebKitTypes(what) : nil;
  if (!data || types.count == 0) {
    std::move(done).Run();
    return;
  }
  __block base::OnceClosure then = std::move(done);
  [data removeDataOfTypes:types
            modifiedSince:begin.is_null() ? [NSDate distantPast] : begin.ToNSDate()
        completionHandler:^{
          std::move(then).Run();
        }];
}

void SystemPage::SetCookies(const SystemStore& store,
                            const std::vector<net::CanonicalCookie>& cookies,
                            base::OnceCallback<void(size_t)> done) {
  WKWebsiteDataStore* data =
      Available() && !cookies.empty() && LoadWebKit("copying cookies") ? StoreFor(store) : nil;
  NSMutableArray<NSHTTPCookie*>* made = [NSMutableArray array];
  for (const net::CanonicalCookie& cookie : cookies) {
    if (NSHTTPCookie* each = WebKitCookie(cookie)) {
      [made addObject:each];
    }
  }
  if (!data || made.count == 0) {
    std::move(done).Run(0);
    return;
  }
  __block base::OnceCallback<void(size_t)> then = std::move(done);
  __block NSUInteger left = made.count;
  for (NSHTTPCookie* cookie in made) {
    [data.httpCookieStore setCookie:cookie
                  completionHandler:^{
                    if (--left == 0) {
                      std::move(then).Run(made.count);
                    }
                  }];
  }
}

void SystemPage::GetCookies(const SystemStore& store,
                            const std::string& site,
                            base::OnceCallback<void(std::vector<net::CanonicalCookie>)> done) {
  WKWebsiteDataStore* data = Available() && LoadWebKit("copying cookies") ? StoreFor(store) : nil;
  if (!data) {
    std::move(done).Run({});
    return;
  }
  __block base::OnceCallback<void(std::vector<net::CanonicalCookie>)> then = std::move(done);
  const std::string of = site;
  [data.httpCookieStore getAllCookies:^(NSArray<NSHTTPCookie*>* all) {
    std::vector<net::CanonicalCookie> of_site;
    size_t matched = 0;
    size_t dated = 0;
    for (NSHTTPCookie* cookie in all) {
      std::string domain = base::SysNSStringToUTF8(cookie.domain);
      if (!HostOfSite(domain.starts_with('.') ? domain.substr(1) : domain, of)) {
        continue;
      }
      ++matched;
      dated += !CreatedAt(cookie).is_null();
      if (std::unique_ptr<net::CanonicalCookie> made = ChromiumCookie(cookie)) {
        of_site.push_back(std::move(*made));
      }
    }
    fprintf(stderr,
            "browser: system store has %lu cookies, %zu of %s, %zu Chromium takes, %zu dated\n",
            static_cast<unsigned long>(all.count), matched, of.c_str(), of_site.size(), dated);
    std::move(then).Run(std::move(of_site));
  }];
}

}
