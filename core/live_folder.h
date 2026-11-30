#ifndef BROWSER_CORE_LIVE_FOLDER_H_
#define BROWSER_CORE_LIVE_FOLDER_H_

#include "base/functional/callback.h"
#include "browser_core/live_folder_rule.h"
#include "browser_core/public/browser_core.h"

class Profile;

namespace browser_core {

void FetchSourceLists(Profile* profile,
                      int source,
                      bool refresh,
                      base::OnceCallback<void(const live_folder::Kept&)> done);

void FetchLiveFolder(bc_id folder, bool refresh);

void DropLiveFolderFetch(bc_id folder);

}

#endif
