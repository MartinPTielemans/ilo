#ifndef BROWSER_CORE_PINNED_URL_H_
#define BROWSER_CORE_PINNED_URL_H_

class GURL;

namespace browser_core {

bool AtPinnedUrl(const GURL& pinned, const GURL& url, const GURL& requested);

}

#endif
