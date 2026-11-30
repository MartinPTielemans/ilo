#ifndef BROWSER_CORE_DIALOG_KEYS_H_
#define BROWSER_CORE_DIALOG_KEYS_H_

#include "build/build_config.h"
#include "ui/gfx/native_ui_types.h"

namespace content {
class WebContents;
}
namespace input {
struct NativeWebKeyboardEvent;
}
namespace views {
class Widget;
}

namespace browser_core::dialog_keys {

void Watch(views::Widget* window);

void PageFocused(content::WebContents* page);

void KeyGate(const input::NativeWebKeyboardEvent& key, const char* why);

#if !BUILDFLAG(IS_MAC)
void PageViewFocused(gfx::NativeView view);
#endif

}

#endif
