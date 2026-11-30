#include "browser_core/pages_to_forget.h"

namespace browser_core {

void PagesToForget::Asked(const GURL& url) {
  if (!url.SchemeIsHTTPOrHTTPS()) {
    return;
  }
  pages_.insert(url);
  origins_.insert(url::Origin::Create(url));
}

void PagesToForget::Kept(int unique_id) {
  if (unique_id != 0) {
    navigations_.insert(unique_id);
  }
}

}
