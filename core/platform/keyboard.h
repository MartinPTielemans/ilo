#ifndef BROWSER_CORE_PLATFORM_KEYBOARD_H_
#define BROWSER_CORE_PLATFORM_KEYBOARD_H_

#include <memory>
#include <string>

#include "browser_core/shortcut_key.h"
#include "build/build_config.h"

#if BUILDFLAG(IS_MAC)
#include "base/functional/callback.h"
#include "ui/gfx/native_ui_types.h"
#endif

namespace input {
struct NativeWebKeyboardEvent;
}
namespace ui {
class KeyEvent;
}

namespace browser_core::platform {

std::string LatinKey(const input::NativeWebKeyboardEvent& event);

const SplitLayout& SplitLayoutOf(const input::NativeWebKeyboardEvent& event);

const std::string& TabKeysByPlaceOf(const input::NativeWebKeyboardEvent& event);

void StopHearingLayouts();

#if BUILDFLAG(IS_MAC)
std::unique_ptr<ui::KeyEvent> KeyBehindCharacter(const ui::KeyEvent& character);

class UnheardKeys {
 public:
  UnheardKeys(gfx::NativeWindow window,
              base::RepeatingCallback<void(const ui::KeyEvent&)> unheard);
  UnheardKeys(const UnheardKeys&) = delete;
  UnheardKeys& operator=(const UnheardKeys&) = delete;
  ~UnheardKeys();

  void Heard();

  struct Watch;

 private:
  std::unique_ptr<Watch> watch_;
};
#endif

}

#endif
