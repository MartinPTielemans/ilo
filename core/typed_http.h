#ifndef BROWSER_CORE_TYPED_HTTP_H_
#define BROWSER_CORE_TYPED_HTTP_H_

#include <string_view>

class GURL;

namespace browser_core {

bool TypedHttp(std::string_view typed, const GURL& url);

}

#endif
