#ifndef BROWSER_CORE_DOWNLOADS_H_
#define BROWSER_CORE_DOWNLOADS_H_

#include "base/functional/function_ref.h"
#include "base/time/time.h"
#include "browser_core/public/browser_core.h"

class Profile;

namespace browser_core {

void RegisterDownloadPrefs();

void ObserveDownloads(Profile* profile);

void ActOnDownload(bc_id id, int action);

void ClearDownloads(bc_id profile, bool off_the_record);

void ForEachEndedDownload(
    base::FunctionRef<void(bc_id id, Profile* profile, base::Time ended)> each);

void FindDownloadIcon(bc_id id);

void AnswerAgentDownload(bc_id id, bool keep);

}

#endif
