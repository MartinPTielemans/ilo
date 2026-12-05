#ifndef BROWSER_CORE_HELD_KEYS_H_
#define BROWSER_CORE_HELD_KEYS_H_

#include <cstddef>

#include "base/auto_reset.h"
#include "browser_core/public/browser_core.h"

namespace input {
struct NativeWebKeyboardEvent;
}

namespace browser_core::held_keys {

struct Asking {
  bc_id tab = 0;
  const input::NativeWebKeyboardEvent* key = nullptr;
};

[[nodiscard]] base::AutoReset<Asking> AskingAbout(bc_id tab,
                                                  const input::NativeWebKeyboardEvent& key);

void Hold(bool in_core);

bool Holds(bc_id tab, const input::NativeWebKeyboardEvent& event);

void Answered(bc_id tab, const input::NativeWebKeyboardEvent& key, bool used);

bool AnsweredLate(const input::NativeWebKeyboardEvent& key);

void Give(void (*take)(void* context, const bc_key* keys, size_t count), void* context);

}

#endif
