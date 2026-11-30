#ifndef BROWSER_CORE_AD_BLOCK_LIST_CHECK_H_
#define BROWSER_CORE_AD_BLOCK_LIST_CHECK_H_

#include <cstddef>
#include <optional>
#include <string_view>

#include "base/time/time.h"

namespace browser_core::ad_block_list_check {

inline constexpr base::TimeDelta kLookEvery = base::Hours(1);

bool PageLooks(base::TimeTicks last_look, base::TimeTicks now);

size_t Rules(std::string_view list);

std::optional<base::Time> Updated(std::string_view list);

enum class Download {
  kTaken,
  kRefused,
  kNothingNew,
};

Download Judge(std::string_view downloaded, std::optional<std::string_view> last_good);

}

#endif
