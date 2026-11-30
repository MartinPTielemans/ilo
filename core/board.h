#ifndef BROWSER_CORE_BOARD_H_
#define BROWSER_CORE_BOARD_H_

#include <cstdint>
#include <string_view>

#include "base/containers/span.h"
#include "base/functional/callback.h"

class Profile;

namespace browser_core {

void RegisterBoards();

bool AddCapture(Profile* profile,
                std::string_view id,
                base::span<const uint8_t> png,
                base::OnceCallback<void(bool)> done);

}

#endif
