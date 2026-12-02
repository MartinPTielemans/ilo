#ifndef BROWSER_CORE_SYNC_SIGN_IN_H_
#define BROWSER_CORE_SYNC_SIGN_IN_H_

#include <string_view>

#include "base/values.h"
#include "url/gurl.h"

namespace browser_core::sync_sign_in {

inline constexpr char kClientId[] = "ilo";

GURL AuthorizeUrl(const GURL& server,
                  const GURL& redirect,
                  std::string_view state,
                  std::string_view challenge,
                  bool google);

bool OffersGoogle(const base::DictValue& discovery);

bool GoogleRemoved(int status);

bool RefreshRefused(int status, const base::DictValue* answer);

}

#endif
