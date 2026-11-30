#ifndef BROWSER_CORE_AD_BLOCK_CARRY_H_
#define BROWSER_CORE_AD_BLOCK_CARRY_H_

#include <optional>
#include <string>

#include "base/files/file_path.h"

namespace browser_core::ad_block_carry {

std::optional<std::string> OldFilters(const base::FilePath& folder);

}

#endif
