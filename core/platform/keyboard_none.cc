#include "browser_core/platform/keyboard.h"

namespace browser_core::platform {

std::string LatinKey(const input::NativeWebKeyboardEvent&) {
  return std::string();
}

const SplitLayout& SplitLayoutOf(const input::NativeWebKeyboardEvent&) {
  static const SplitLayout kNone;
  return kNone;
}

const std::string& TabKeysByPlaceOf(const input::NativeWebKeyboardEvent&) {
  static const std::string kNone;
  return kNone;
}

void StopHearingLayouts() {}

}
