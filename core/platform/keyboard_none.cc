#include "browser_core/platform/keyboard.h"

namespace browser_core::platform {

std::string LatinKey(const input::NativeWebKeyboardEvent&) {
  return std::string();
}

const SplitLayout& SplitLayoutOf(const input::NativeWebKeyboardEvent&) {
  static const SplitLayout kNone;
  return kNone;
}

const TabKeys& TabKeysOf(const input::NativeWebKeyboardEvent&) {
  static const TabKeys kNone;
  return kNone;
}

void StopHearingLayouts() {}

}
