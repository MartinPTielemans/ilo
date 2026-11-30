#include <xkbcommon/xkbcommon.h>

#include <optional>

#include "testing/gtest/include/gtest/gtest.h"
#include "ui/events/keycodes/dom/dom_code.h"
#include "ui/events/ozone/layout/xkb/xkb_evdev_codes.h"
#include "ui/events/ozone/layout/xkb/xkb_keyboard_layout_engine.h"

namespace browser_core {
namespace {

TEST(XkbNoKeymapTest, NothingWithNoKeymap) {
  ui::XkbEvdevCodes codes;
  ui::XkbKeyboardLayoutEngine engine(codes);
  EXPECT_EQ(engine.UpdateModifiers(1, 0, 0, 0), 0);
  EXPECT_EQ(engine.GetDomCodeByKeysym(XKB_KEY_a, std::nullopt), ui::DomCode::NONE);
}

}
}
