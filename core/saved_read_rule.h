#ifndef BROWSER_CORE_SAVED_READ_RULE_H_
#define BROWSER_CORE_SAVED_READ_RULE_H_

#include <cstddef>
#include <cstdint>
#include <string>

class GURL;

namespace browser_core {

inline constexpr size_t kSavedReadMaxBytes = 4 << 20;
inline constexpr int64_t kSavedReadMaxMilliseconds = 30'000;

std::string SavedReadRefusal(const GURL& url,
                             bool off_the_record,
                             size_t max_bytes,
                             int64_t timeout_ms);

size_t SavedReadBytes(size_t max_bytes);
int64_t SavedReadMilliseconds(int64_t timeout_ms);

bool SavedReadFollows(const GURL& asked, const GURL& to);

}

#endif
