#include "browser_core/platform/keyboard.h"

#import <AppKit/AppKit.h>
#include <Carbon/Carbon.h>

#include <iterator>
#include <string_view>
#include <utility>
#include <vector>

#include "base/apple/foundation_util.h"
#include "base/apple/owned_objc.h"
#include "base/apple/scoped_cftyperef.h"
#include "base/functional/bind.h"
#include "base/location.h"
#include "base/memory/weak_ptr.h"
#include "base/no_destructor.h"
#include "base/strings/utf_string_conversions.h"
#include "base/task/single_thread_task_runner.h"
#include "components/input/native_web_keyboard_event.h"
#include "ui/events/event.h"
#include "ui/events/keycodes/dom/dom_code.h"
#include "ui/events/keycodes/dom/dom_keyboard_layout_map.h"
#include "ui/events/keycodes/dom/keycode_converter.h"
#include "ui/events/keycodes/keyboard_code_conversion_mac.h"

@interface BrowserCoreKeyBinding : NSResponder
@property(nonatomic) BOOL noop;
@end

@implementation BrowserCoreKeyBinding
@synthesize noop = _noop;
- (void)doCommandBySelector:(SEL)selector {
  _noop = selector == @selector(noop:);
}
- (void)insertText:(id)text {
}
@end

namespace browser_core::platform {

namespace {

struct SplitLayouts {
  SplitLayout layout;
  TabKeys tab_keys;
  bool stale = true;
  bool tabs_stale = true;
  bool hearing = false;
};

SplitLayouts& Split() {
  static base::NoDestructor<SplitLayouts> layouts;
  return *layouts;
}

void LayoutChanged(CFNotificationCenterRef, void*, CFNotificationName, const void*, CFDictionaryRef) {
  Split().stale = true;
  Split().tabs_stale = true;
}

SplitLayouts& Heard() {
  SplitLayouts& split = Split();
  if (!split.hearing) {
    CFNotificationCenterAddObserver(CFNotificationCenterGetDistributedCenter(), &split,
                                    &LayoutChanged, kTISNotifySelectedKeyboardInputSourceChanged,
                                    nullptr, CFNotificationSuspensionBehaviorDeliverImmediately);
    split.hearing = true;
  }
  return split;
}

LayoutKeys TypedWith(UInt32 modifiers) {
  base::apple::ScopedCFTypeRef<TISInputSourceRef> source(TISCopyCurrentKeyboardLayoutInputSource());
  CFDataRef data = source ? base::apple::CFCast<CFDataRef>(TISGetInputSourceProperty(
                                source.get(), kTISPropertyUnicodeKeyLayoutData))
                          : nullptr;
  if (!data) {
    return LayoutKeys();
  }
  const auto* layout = reinterpret_cast<const UCKeyboardLayout*>(CFDataGetBytePtr(data));
  std::vector<std::pair<std::string, std::string>> typed;
  for (UInt16 code = 0; code <= kVK_JIS_Underscore; code++) {
    if (code > kVK_ANSI_Grave && code != kVK_JIS_Yen && code != kVK_JIS_Underscore) {
      continue;
    }
    UInt32 dead = 0;
    UniChar chars[4] = {};
    UniCharCount length = 0;
    UCKeyTranslate(layout, code, kUCKeyActionDown, modifiers, LMGetKbdType(), 0, &dead,
                   std::size(chars), &length, chars);
    if (dead) {
      UCKeyTranslate(layout, kVK_Space, kUCKeyActionDown, modifiers, LMGetKbdType(), 0, &dead,
                     std::size(chars), &length, chars);
    }
    const std::string name = ui::KeycodeConverter::DomCodeToCodeString(
        ui::KeycodeConverter::NativeKeycodeToDomCode(code));
    if (!name.empty()) {
      typed.emplace_back(name, base::UTF16ToUTF8(std::u16string_view(
                                   reinterpret_cast<const char16_t*>(chars), length)));
    }
  }
  return LayoutKeys(std::move(typed));
}

}

const SplitLayout& SplitLayoutOf(const input::NativeWebKeyboardEvent&) {
  SplitLayouts& split = Heard();
  if (split.stale) {
    split.layout = SplitLayout(ui::GenerateDomKeyboardLayoutMap());
    split.stale = false;
  }
  return split.layout;
}

const TabKeys& TabKeysOf(const input::NativeWebKeyboardEvent&) {
  SplitLayouts& split = Heard();
  if (split.tabs_stale) {
    split.tab_keys = TabKeysOn(TypedWith((shiftKey >> 8) & 0xFF), TypedWith((cmdKey >> 8) & 0xFF),
                               TypedWith(((cmdKey | shiftKey) >> 8) & 0xFF));
    split.tabs_stale = false;
  }
  return split.tab_keys;
}

void StopHearingLayouts() {
  SplitLayouts& split = Split();
  if (split.hearing) {
    CFNotificationCenterRemoveObserver(CFNotificationCenterGetDistributedCenter(), &split,
                                       kTISNotifySelectedKeyboardInputSourceChanged, nullptr);
    split.hearing = false;
  }
}

std::string LatinKey(const input::NativeWebKeyboardEvent& event) {
  NSEvent* key = event.os_event.Get();
  if (!key || key.type != NSEventTypeKeyDown) {
    return std::string();
  }
  base::apple::ScopedCFTypeRef<TISInputSourceRef> layout(TISCopyCurrentKeyboardLayoutInputSource());
  CFBooleanRef latin_layout =
      layout ? base::apple::CFCast<CFBooleanRef>(TISGetInputSourceProperty(
                   layout.get(), kTISPropertyInputSourceIsASCIICapable))
             : nullptr;
  if (!latin_layout || CFBooleanGetValue(latin_layout)) {
    return std::string();
  }
  base::apple::ScopedCFTypeRef<TISInputSourceRef> latin(
      TISCopyCurrentASCIICapableKeyboardLayoutInputSource());
  if (!latin) {
    return std::string();
  }
  const UInt32 shift = (key.modifierFlags & NSEventModifierFlagShift) ? (shiftKey >> 8) & 0xFF : 0;
  UInt32 dead = 0;
  const UniChar typed = ui::TranslatedUnicodeCharFromKeyCode(
      latin.get(), key.keyCode, kUCKeyActionDown, shift, LMGetKbdType(), &dead);
  if (typed <= 0x20 || typed >= 0x7F) {
    return std::string();
  }
  return std::string(1, static_cast<char>(typed));
}

std::unique_ptr<ui::KeyEvent> KeyBehindCharacter(const ui::KeyEvent& character) {
  NSEvent* key = NSApp.currentEvent;
  if (!character.is_char() || character.HasNativeEvent() || !key ||
      key.type != NSEventTypeKeyDown || key.characters.length != 1 ||
      [key.characters characterAtIndex:0] != character.GetCharacter()) {
    return nullptr;
  }
  return std::make_unique<ui::KeyEvent>(base::apple::OwnedNSEvent(key));
}

struct UnheardKeys::Watch {
  void GoingDown(NSEvent* event) {
    const NSEventModifierFlags held = event.modifierFlags;
    if (event.window != window || !(held & NSEventModifierFlagControl) ||
        (held & NSEventModifierFlagCommand)) {
      return;
    }
    BrowserCoreKeyBinding* binding = [[BrowserCoreKeyBinding alloc] init];
    [binding interpretKeyEvents:@[ event ]];
    if (!binding.noop) {
      return;
    }
    going_down = event;
    menu_took = false;
    base::SingleThreadTaskRunner::GetCurrentDefault()->PostTask(
        FROM_HERE, base::BindOnce(&Watch::Dispatched, weak.GetWeakPtr(),
                                  base::apple::OwnedNSEvent(event)));
  }

  void Dispatched(base::apple::OwnedNSEvent event) {
    if (going_down != event.Get()) {
      return;
    }
    going_down = nil;
    if (menu_took) {
      return;
    }
    const ui::KeyEvent key(event);
    const base::RepeatingCallback<void(const ui::KeyEvent&)> run = unheard;
    run.Run(key);
  }

  NSWindow* __weak window = nil;
  id monitor = nil;
  id menus = nil;
  NSEvent* going_down = nil;
  bool menu_took = false;
  base::RepeatingCallback<void(const ui::KeyEvent&)> unheard;
  base::WeakPtrFactory<Watch> weak{this};
};

UnheardKeys::UnheardKeys(gfx::NativeWindow window,
                         base::RepeatingCallback<void(const ui::KeyEvent&)> unheard)
    : watch_(std::make_unique<Watch>()) {
  Watch* watch = watch_.get();
  watch->window = window.GetNativeNSWindow();
  watch->unheard = std::move(unheard);
  watch->monitor = [NSEvent addLocalMonitorForEventsMatchingMask:NSEventMaskKeyDown
                                                         handler:^NSEvent*(NSEvent* event) {
                                                           watch->GoingDown(event);
                                                           return event;
                                                         }];
  watch->menus = [NSNotificationCenter.defaultCenter
      addObserverForName:NSMenuDidSendActionNotification
                  object:nil
                   queue:nil
              usingBlock:^(NSNotification*) {
                if (watch->going_down) {
                  watch->menu_took = true;
                }
              }];
}

UnheardKeys::~UnheardKeys() {
  [NSEvent removeMonitor:watch_->monitor];
  [NSNotificationCenter.defaultCenter removeObserver:watch_->menus];
}

void UnheardKeys::Heard() {
  if (watch_->going_down && NSApp.currentEvent == watch_->going_down) {
    watch_->going_down = nil;
  }
}

}
