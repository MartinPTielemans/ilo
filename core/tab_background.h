#ifndef BROWSER_CORE_TAB_BACKGROUND_H_
#define BROWSER_CORE_TAB_BACKGROUND_H_

#include <array>
#include <cstddef>
#include <cstdint>
#include <optional>

#include "base/time/time.h"

namespace browser_core {

class TabBackground {
 public:
  static constexpr base::TimeDelta kSettle = base::Milliseconds(250);
  static constexpr std::array<base::TimeDelta, 8> kWaits = {
      kSettle, kSettle, kSettle, kSettle, kSettle,
      base::Milliseconds(500), base::Seconds(1), base::Seconds(2)};

  struct Step {
    bool tell = false;
    std::optional<base::TimeDelta> wait;
  };

  Step Changed(std::optional<uint32_t> argb, bool shown, base::TimeTicks now);
  Step Covered(bool covered, bool shown, base::TimeTicks now);
  Step Settled(bool shown, base::TimeTicks now);
  Step LeftPage(bool shown);

  std::optional<uint32_t> color() const { return color_; }
  bool waiting() const { return waiting_; }

 private:
  Step Keep(bool shown, base::TimeTicks now);

  std::optional<uint32_t> page_;
  bool covered_ = false;
  std::optional<uint32_t> color_;
  base::TimeTicks changed_at_;
  bool waiting_ = false;
  size_t wait_ = 0;
};

}

#endif
