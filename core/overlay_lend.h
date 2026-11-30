#ifndef BROWSER_CORE_OVERLAY_LEND_H_
#define BROWSER_CORE_OVERLAY_LEND_H_

#include <cstdint>

#include "base/functional/function_ref.h"

namespace browser_core {

class OverlayLend {
 public:
  enum class Goes {
    kToUI,
    kToPage,
    kBack,
  };

  void Take(uint64_t selected);

  void UIAsked();
  void PageAsked();

  Goes LetGo(uint64_t selected, bool page_shown, base::FunctionRef<bool(uint64_t)> open);

 private:
  bool lent_ = false;
  uint64_t under_ = 0;
  bool ui_asked_ = false;
};

}

#endif
